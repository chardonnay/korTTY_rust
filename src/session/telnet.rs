//! Telnet framing for a byte-stream terminal.

use std::{
    io::{self, Read, Write},
    net::{Shutdown, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;

const BINARY: u8 = 0;
const ECHO: u8 = 1;
const SGA: u8 = 3;
const TTYPE: u8 = 24;
const NAWS: u8 = 31;

#[cfg(windows)]
const READ_SHUTDOWN_POLL: Duration = Duration::from_millis(500);

pub(super) struct Transport {
    socket: TcpStream,
    output: Arc<Mutex<Output>>,
    closed: Arc<AtomicBool>,
}

pub(super) struct Reader {
    socket: TcpStream,
    output: Arc<Mutex<Output>>,
    parser: Parser,
    closed: Arc<AtomicBool>,
}

pub(super) struct Writer(Arc<Mutex<Output>>);

impl Transport {
    pub(super) fn open(
        socket: TcpStream,
        terminal: &str,
        size: [u16; 2],
    ) -> io::Result<(Self, Reader, Writer)> {
        socket.set_nodelay(true)?;
        socket.set_write_timeout(Some(Duration::from_secs(8)))?;
        // Winsock shutdown may leave a receive on the cloned socket blocked.
        #[cfg(windows)]
        socket.set_read_timeout(Some(READ_SHUTDOWN_POLL))?;
        let mut output = Output::new(socket.try_clone()?, terminal, size);
        for (command, option) in [(DO, ECHO), (DO, SGA), (WILL, SGA), (WILL, NAWS)] {
            output.offer(command, option)?;
        }
        let output = Arc::new(Mutex::new(output));
        let closed = Arc::new(AtomicBool::new(false));
        let reader = Reader {
            socket: socket.try_clone()?,
            output: Arc::clone(&output),
            parser: Parser::default(),
            closed: Arc::clone(&closed),
        };
        let writer = Writer(Arc::clone(&output));
        Ok((
            Self {
                socket,
                output,
                closed,
            },
            reader,
            writer,
        ))
    }

    pub(super) fn resize(&self, size: [u16; 2]) -> io::Result<()> {
        let mut output = self.output.lock().expect("Telnet output lock");
        if output.size == size {
            return Ok(());
        }
        output.size = size;
        if output.local[usize::from(NAWS)] == OptionState::Enabled {
            output.report_size()?;
        }
        Ok(())
    }

    pub(super) fn close(&self) -> io::Result<()> {
        self.closed.store(true, Ordering::Release);
        match self.socket.shutdown(Shutdown::Both) {
            Err(error) if error.kind() == io::ErrorKind::NotConnected => Ok(()),
            result => result,
        }
    }
}

impl Read for Reader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while !self.closed.load(Ordering::Acquire) {
            let count = match self.socket.read(buffer) {
                Err(_) if self.closed.load(Ordering::Acquire) => return Ok(0),
                #[cfg(windows)]
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    continue;
                }
                result => result?,
            };
            if count == 0 {
                return Ok(0);
            }
            let mut written = 0;
            for index in 0..count {
                if let Some(byte) = self.parser.consume(buffer[index], &self.output)? {
                    buffer[written] = byte;
                    written += 1;
                }
            }
            if written != 0 {
                return Ok(written);
            }
        }
        Ok(0)
    }
}

impl Write for Writer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut output = self.0.lock().expect("Telnet output lock");
        let binary = output.local[usize::from(BINARY)] == OptionState::Enabled;
        let mut wire = Vec::with_capacity(bytes.len());
        let mut input = bytes.iter().copied().peekable();
        while let Some(byte) = input.next() {
            push_escaped(&mut wire, byte);
            // The terminal sends bare CR for Enter. NVT peers expect CR LF.
            if !binary && byte == b'\r' && input.peek() != Some(&b'\n') {
                wire.push(b'\n');
            }
        }
        output.socket.write_all(&wire)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum OptionState {
    #[default]
    Disabled,
    Offered,
    Enabled,
}

struct Output {
    socket: TcpStream,
    local: [OptionState; 256],
    remote: [OptionState; 256],
    terminal: String,
    size: [u16; 2],
}

impl Output {
    fn new(socket: TcpStream, terminal: &str, size: [u16; 2]) -> Self {
        Self {
            socket,
            local: [OptionState::Disabled; 256],
            remote: [OptionState::Disabled; 256],
            terminal: terminal.to_ascii_uppercase(),
            size,
        }
    }

    fn offer(&mut self, command: u8, option: u8) -> io::Result<()> {
        let states = if command == WILL {
            &mut self.local
        } else {
            &mut self.remote
        };
        states[usize::from(option)] = OptionState::Offered;
        self.socket.write_all(&[IAC, command, option])
    }

    fn negotiate(&mut self, command: u8, option: u8) -> io::Result<()> {
        let is_local = matches!(command, DO | DONT);
        let (states, enable, disable, supported) = if is_local {
            (
                &mut self.local,
                WILL,
                WONT,
                matches!(option, BINARY | SGA | TTYPE | NAWS),
            )
        } else {
            (
                &mut self.remote,
                DO,
                DONT,
                matches!(option, BINARY | ECHO | SGA),
            )
        };
        let state = &mut states[usize::from(option)];
        if matches!(command, WONT | DONT) {
            if *state == OptionState::Enabled {
                self.socket.write_all(&[IAC, disable, option])?;
            }
            *state = OptionState::Disabled;
        } else if !supported {
            self.socket.write_all(&[IAC, disable, option])?;
        } else if *state != OptionState::Enabled {
            if *state == OptionState::Disabled {
                self.socket.write_all(&[IAC, enable, option])?;
            }
            *state = OptionState::Enabled;
            if is_local && option == NAWS {
                self.report_size()?;
            }
        }
        Ok(())
    }

    fn terminal_type(&mut self) -> io::Result<()> {
        if self.local[usize::from(TTYPE)] == OptionState::Enabled {
            let mut payload = vec![0]; // IS
            payload.extend(self.terminal.bytes());
            write_suboption(&mut self.socket, TTYPE, &payload)?;
        }
        Ok(())
    }

    fn report_size(&mut self) -> io::Result<()> {
        let [columns, rows] = self.size;
        let [column_high, column_low] = columns.to_be_bytes();
        let [row_high, row_low] = rows.to_be_bytes();
        write_suboption(
            &mut self.socket,
            NAWS,
            &[column_high, column_low, row_high, row_low],
        )
    }
}

fn write_suboption(socket: &mut TcpStream, option: u8, payload: &[u8]) -> io::Result<()> {
    let mut wire = vec![IAC, SB, option];
    for &byte in payload {
        push_escaped(&mut wire, byte);
    }
    wire.extend([IAC, SE]);
    socket.write_all(&wire)
}

fn push_escaped(wire: &mut Vec<u8>, byte: u8) {
    wire.push(byte);
    if byte == IAC {
        wire.push(IAC);
    }
}

#[derive(Default)]
struct Parser {
    state: State,
    binary: bool,
    after_cr: bool,
}

#[derive(Default)]
enum State {
    #[default]
    Data,
    Command,
    Option(u8),
    Suboption,
    SubData(Suboption),
    SubCommand(Suboption),
}

// Only an exact TTYPE SEND message is meaningful to this client.
struct Suboption {
    option: u8,
    length: usize,
    first: u8,
}

impl Suboption {
    fn add(&mut self, byte: u8) {
        if self.length == 0 {
            self.first = byte;
        }
        self.length = (self.length + 1).min(2);
    }
}

impl Parser {
    fn consume(&mut self, byte: u8, output: &Mutex<Output>) -> io::Result<Option<u8>> {
        self.state = match std::mem::take(&mut self.state) {
            State::Data if byte == IAC => State::Command,
            State::Command if byte == IAC => return Ok(self.data(byte)),
            State::Data => return Ok(self.data(byte)),
            State::Command if matches!(byte, DO | DONT | WILL | WONT) => State::Option(byte),
            State::Command if byte == SB => State::Suboption,
            State::Command => State::Data,
            State::Option(command) => {
                let mut output = output.lock().expect("Telnet output lock");
                output.negotiate(command, byte)?;
                self.binary = output.remote[usize::from(BINARY)] == OptionState::Enabled;
                State::Data
            }
            State::Suboption => State::SubData(Suboption {
                option: byte,
                length: 0,
                first: 0,
            }),
            State::SubData(suboption) if byte == IAC => State::SubCommand(suboption),
            State::SubData(mut suboption) => {
                suboption.add(byte);
                State::SubData(suboption)
            }
            State::SubCommand(suboption) if byte == SE => {
                if suboption.option == TTYPE && suboption.length == 1 && suboption.first == 1 {
                    output.lock().expect("Telnet output lock").terminal_type()?;
                }
                State::Data
            }
            State::SubCommand(mut suboption) => {
                suboption.add(byte);
                State::SubData(suboption)
            }
        };
        Ok(None)
    }

    fn data(&mut self, byte: u8) -> Option<u8> {
        let after_cr = std::mem::replace(&mut self.after_cr, !self.binary && byte == b'\r');
        if !self.binary && after_cr && byte == 0 {
            None
        } else {
            Some(byte)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{net::TcpListener, sync::mpsc, thread};

    use super::*;

    fn expect_wire(peer: &mut TcpStream, expected: &[u8]) {
        let mut wire = vec![0; expected.len()];
        peer.read_exact(&mut wire).unwrap();
        assert_eq!(wire, expected);
    }

    #[test]
    fn closing_transport_wakes_an_idle_reader_without_waiting_for_the_peer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (peer, _) = listener.accept().unwrap();
        let (transport, mut reader, _writer) =
            Transport::open(socket, "xterm-256color", [80, 24]).unwrap();
        let (started_tx, started_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            started_tx.send(()).unwrap();
            let _ = done_tx.send(reader.read(&mut [0; 32]));
        });
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        // Let an idle receive cross the Windows polling interval before closing.
        let idle = done_rx.recv_timeout(Duration::from_millis(650));
        let closed = transport.close();
        let stopped = done_rx.recv_timeout(Duration::from_secs(2));
        drop(peer);
        worker.join().unwrap();

        assert!(matches!(idle, Err(mpsc::RecvTimeoutError::Timeout)));
        closed.unwrap();
        assert!(stopped.is_ok_and(|result| result.is_ok_and(|count| count == 0)));
    }

    #[test]
    fn loopback_negotiates_echo_terminal_type_and_window_size() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut peer, _) = listener.accept().unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            expect_wire(
                &mut peer,
                &[IAC, DO, ECHO, IAC, DO, SGA, IAC, WILL, SGA, IAC, WILL, NAWS],
            );
            // Split the initial command and terminate TTYPE in a later write.
            peer.write_all(&[IAC]).unwrap();
            peer.write_all(&[
                WILL, ECHO, IAC, WILL, SGA, IAC, DO, SGA, IAC, DO, NAWS, IAC, DO, TTYPE, IAC, SB,
                TTYPE, 1, IAC,
            ])
            .unwrap();
            peer.write_all(&[SE, IAC, DO, ECHO]).unwrap();
            peer.write_all(b"Login: ").unwrap();
            expect_wire(
                &mut peer,
                &[IAC, SB, NAWS, 0, IAC, IAC, 0, 24, IAC, SE, IAC, WILL, TTYPE],
            );
            expect_wire(&mut peer, b"\xff\xfa\x18\x00XTERM-256COLOR\xff\xf0");
            expect_wire(&mut peer, &[IAC, WONT, ECHO]);
            expect_wire(&mut peer, &[IAC, SB, NAWS, 0, 90, 0, 45, IAC, SE]);
            expect_wire(&mut peer, b"operator\r\n");
            peer.write_all(b"operator\r\0\n\xff\xff").unwrap();
        });

        let socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let (transport, mut reader, mut writer) =
            Transport::open(socket, "xterm-256color", [255, 24]).unwrap();
        let mut prompt = [0; 7];
        reader.read_exact(&mut prompt).unwrap();
        assert_eq!(&prompt, b"Login: ");
        transport.resize([90, 45]).unwrap();
        writer.write_all(b"operator\r").unwrap();
        let mut response = Vec::new();
        reader.read_to_end(&mut response).unwrap();
        assert_eq!(response, b"operator\r\n\xff");
        transport.close().unwrap();
        peer.join().unwrap();
    }

    #[test]
    fn binary_options_preserve_application_bytes_and_reject_unknown_options() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut peer, _) = listener.accept().unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            expect_wire(
                &mut peer,
                &[IAC, DO, ECHO, IAC, DO, SGA, IAC, WILL, SGA, IAC, WILL, NAWS],
            );
            peer.write_all(&[IAC, DO, BINARY, IAC, WILL, BINARY, IAC, WILL, 99])
                .unwrap();
            peer.write_all(b"\r\0\xff\xff").unwrap();
            expect_wire(
                &mut peer,
                &[IAC, WILL, BINARY, IAC, DO, BINARY, IAC, DONT, 99],
            );
            expect_wire(&mut peer, b"\r\0\xff\xff");
        });

        let socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let (transport, mut reader, mut writer) =
            Transport::open(socket, "vt100", [80, 24]).unwrap();
        let mut bytes = [0; 3];
        reader.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"\r\0\xff");
        writer.write_all(&bytes).unwrap();
        peer.join().unwrap();
        transport.close().unwrap();
    }
}
