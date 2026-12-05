#![cfg(windows)]

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kortty_pty::{LaunchOptions, LocalShell, Pty, PtyWriter};

const CASE: &str = "KORTTY_NATIVE_PROMPT_FIXTURE";
const A: &[u8] = b"\x1b]133;A\x07";
const B: &[u8] = b"\x1b]133;B\x07";
const BASH_PROGRAM: &str = "KORTTY_TEST_WINDOWS_BASH";
const PWSH_PROGRAM: &str = "KORTTY_TEST_WINDOWS_PWSH";

#[test]
fn native_windows_shells_emit_fresh_prompt_boundaries_only_when_enabled() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!(
        "kortty-native-prompt-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir(&root).unwrap();
    let result = std::panic::catch_unwind(|| {
        for shell in ["cmd", "powershell"] {
            for enabled in [false, true] {
                let child = Command::new(env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "fixture_windows_prompt",
                        "--ignored",
                        "--nocapture",
                    ])
                    .env(CASE, shell)
                    .env(
                        "KORTTY_NATIVE_PROMPT_ENABLED",
                        if enabled { "1" } else { "0" },
                    )
                    .env("KORTTY_NATIVE_PROMPT_ROOT", &root)
                    .env("APPDATA", &root)
                    .env("LOCALAPPDATA", &root)
                    .env("USERPROFILE", &root)
                    .env("TEMP", &root)
                    .env("TMP", &root)
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn()
                    .unwrap();
                eprintln!("owned native shell fixture PID {}", child.id());
                let output = child.wait_with_output().unwrap();
                assert!(
                    output.status.success(),
                    "{shell} enabled={enabled}\n{}\n{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
            }
        }
    });
    // The child process owns every profile/cache file in this newly created root.
    assert!(root.starts_with(env::temp_dir()));
    fs::remove_dir_all(&root).unwrap();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

#[test]
#[ignore = "requires an explicitly selected native Git Bash executable"]
fn native_windows_git_bash_preserves_startup_and_emits_shell_marks() {
    let program = PathBuf::from(
        env::var_os(BASH_PROGRAM)
            .expect("set KORTTY_TEST_WINDOWS_BASH to an approved full Git Bash path"),
    );
    assert!(program.is_absolute() && program.is_file());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!("kortty-git-bash-{}-{stamp}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("cwd proof'")).unwrap();
    const RC: &str = "printf '%s-%s\\n' startup verified\nPS1='bash fixture> '\n";
    const PROFILE: &str = "printf '%s-%s\\n' login verified\n. ~/.bashrc\n";
    fs::write(root.join(".bashrc"), RC).unwrap();
    fs::write(root.join(".bash_profile"), PROFILE).unwrap();
    let checked = std::panic::catch_unwind(|| {
        for (case, flags, enabled) in [
            ("bash", "-i", false),
            ("bash", "-i", true),
            ("bash", "-il", true),
            ("git-bash", "-il", false),
            ("git-bash", "-il", true),
        ] {
            let child = Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "fixture_windows_prompt",
                    "--ignored",
                    "--nocapture",
                ])
                .env(CASE, case)
                .env(BASH_PROGRAM, &program)
                .env("KORTTY_TEST_WINDOWS_BASH_FLAGS", flags)
                .env(
                    "KORTTY_NATIVE_PROMPT_ENABLED",
                    if enabled { "1" } else { "0" },
                )
                .env("KORTTY_NATIVE_PROMPT_ROOT", &root)
                .env("HOME", &root)
                .env("USERPROFILE", &root)
                .env("APPDATA", &root)
                .env("LOCALAPPDATA", &root)
                .env("TEMP", &root)
                .env("TMP", &root)
                .env_remove("BASH_ENV")
                .env_remove("ENV")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            eprintln!("owned Git Bash fixture PID {}", child.id());
            let output = child.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "Git Bash {case} {flags} enabled={enabled}\n{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(fs::read_to_string(root.join(".bashrc")).unwrap(), RC);
            assert_eq!(
                fs::read_to_string(root.join(".bash_profile")).unwrap(),
                PROFILE
            );
            assert!(
                !fs::read_dir(&root).unwrap().any(|entry| entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("kortty-shell-")),
                "private startup wrapper survived child shutdown"
            );
        }
    });
    assert!(root.starts_with(env::temp_dir()));
    fs::remove_dir_all(&root).unwrap();
    if let Err(panic) = checked {
        std::panic::resume_unwind(panic);
    }
}

#[test]
#[ignore = "requires an explicitly selected native PowerShell 7 executable"]
fn native_windows_powershell7_reports_live_prompt_boundaries() {
    let program = PathBuf::from(
        env::var_os(PWSH_PROGRAM)
            .expect("set KORTTY_TEST_WINDOWS_PWSH to an approved full PowerShell 7 path"),
    );
    assert!(program.is_absolute() && program.is_file());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!("kortty-pwsh-{}-{stamp}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let checked = std::panic::catch_unwind(|| {
        for (enabled, no_exit) in [(false, false), (true, false), (true, true)] {
            let child = Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "fixture_windows_prompt",
                    "--ignored",
                    "--nocapture",
                ])
                .env(CASE, "pwsh")
                .env(PWSH_PROGRAM, &program)
                .env(
                    "KORTTY_TEST_WINDOWS_PWSH_NOEXIT",
                    if no_exit { "1" } else { "0" },
                )
                .env(
                    "KORTTY_NATIVE_PROMPT_ENABLED",
                    if enabled { "1" } else { "0" },
                )
                .env("KORTTY_NATIVE_PROMPT_ROOT", &root)
                .env("USERPROFILE", &root)
                .env("APPDATA", &root)
                .env("LOCALAPPDATA", &root)
                .env("TEMP", &root)
                .env("TMP", &root)
                .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
                .env("POWERSHELL_UPDATECHECK", "Off")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            eprintln!("owned PowerShell 7 fixture PID {}", child.id());
            let output = child.wait_with_output().unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                output.status.success(),
                "pwsh enabled={enabled} -NoExit={no_exit}\n{stderr}"
            );
            eprintln!("{stderr}");
        }
    });
    assert!(root.starts_with(env::temp_dir()));
    fs::remove_dir_all(&root).unwrap();
    if let Err(panic) = checked {
        std::panic::resume_unwind(panic);
    }
}

#[test]
#[ignore = "private native shell child fixture"]
fn fixture_windows_prompt() {
    let Some(case) = env::var_os(CASE) else {
        return;
    };
    let pwsh = case == "pwsh";
    let powershell = case == "powershell" || pwsh;
    let git_preset = case == "git-bash";
    let bash = case == "bash" || git_preset;
    let enabled = env::var("KORTTY_NATIVE_PROMPT_ENABLED").as_deref() == Ok("1");
    let root = PathBuf::from(env::var_os("KORTTY_NATIVE_PROMPT_ROOT").unwrap());
    let preset = if powershell {
        LocalShell::PowerShell
    } else if git_preset {
        LocalShell::GitBash
    } else {
        LocalShell::CommandPrompt
    };
    if git_preset {
        let discovered = kortty_pty::shell_program(preset).unwrap();
        let expected = PathBuf::from(env::var_os(BASH_PROGRAM).unwrap());
        assert_eq!(
            discovered.canonicalize().unwrap(),
            expected.canonicalize().unwrap()
        );
        assert!(kortty_pty::available_local_shells().contains(&preset));
    }
    let mut command = if pwsh {
        vec![env::var(PWSH_PROGRAM).unwrap()]
    } else if bash {
        vec![
            env::var(BASH_PROGRAM).unwrap(),
            env::var("KORTTY_TEST_WINDOWS_BASH_FLAGS").unwrap(),
        ]
    } else {
        vec![
            kortty_pty::shell_program(preset)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        ]
    };
    let working_directory = if pwsh {
        let directory = root.join("cwd proof");
        fs::create_dir_all(&directory).unwrap();
        directory
    } else if bash {
        root.join("cwd proof'")
    } else {
        root
    };
    if !bash {
        fs::write(
            working_directory.join("cwd proof.txt"),
            "kortty-fixture-directory\n",
        )
        .unwrap();
        command.extend(
            if powershell {
                ["-NoProfile", "-NoLogo"]
            } else {
                ["/d", "/q"]
            }
            .map(str::to_owned),
        );
    }
    if pwsh && env::var("KORTTY_TEST_WINDOWS_PWSH_NOEXIT").as_deref() == Ok("1") {
        command.push("-NoExit".into());
    }
    let mut pty = Pty::spawn_with_options(
        100,
        24,
        "xterm-256color",
        &LaunchOptions {
            shell: if git_preset {
                preset
            } else {
                LocalShell::Default
            },
            command: (!git_preset).then_some(command),
            working_directory: Some(if enabled && !bash {
                working_directory.canonicalize().unwrap()
            } else {
                working_directory
            }),
            shell_integration: enabled,
            ..LaunchOptions::default()
        },
    )
    .unwrap();
    eprintln!("owned native shell PID {}", pty.shell_pid());
    if pwsh {
        // SAFETY: The UTF-16 module name is terminated and the loader owns the module.
        let bundled = unsafe {
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(windows_sys::w!(
                "conpty.dll"
            ))
        };
        eprintln!("PowerShell 7 bundled ConPTY={}", !bundled.is_null());
        if env::var("KORTTY_TEST_WINDOWS_PWSH_BUNDLED").as_deref() == Ok("1") {
            assert!(!bundled.is_null(), "expected the shipped ConPTY host");
        }
    }
    let mut reader = pty.take_reader().unwrap();
    let mut writer = pty.take_writer().unwrap();
    let (send, receive) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut bytes = [0; 4096];
        loop {
            match reader.read(&mut bytes) {
                Ok(0) | Err(_) => break,
                Ok(length) if send.send(bytes[..length].to_vec()).is_err() => break,
                Ok(_) => {}
            }
        }
    });
    let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut output = Vec::new();
        read_until(&receive, &mut writer, &mut output, |bytes| {
            if enabled && !pwsh {
                occurrences(bytes, B) >= 1
            } else if pwsh {
                occurrences(bytes, b"PS>") + occurrences(bytes, b"PS ") > 0
            } else {
                bytes.contains(&b'>')
            }
        });
        if pwsh {
            writer.write_all(b"[Console]::WriteLine(('kortty-' + 'version=') + $PSVersionTable.PSVersion.Major + '/' + [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture + '/' + [bool]$global:__kortty_si_loaded + '/' + (Get-Module PSReadLine).Version); [Console]::Write(\"$([char]27)]9;kortty-osc-probe`a\")\r").unwrap();
            read_until(&receive, &mut writer, &mut output, |bytes| {
                occurrences(bytes, b"kortty-version=7/Arm64/") > 0
            });
            if enabled {
                read_until(&receive, &mut writer, &mut output, |bytes| {
                    followed_by(bytes, b"kortty-version=7/Arm64/True/", B)
                });
                assert!(occurrences(&output, b"kortty-version=7/Arm64/True/") > 0);
            } else {
                assert!(occurrences(&output, b"kortty-version=7/Arm64/False/") > 0);
            }
        }
        if !bash && enabled {
            let before = occurrences(&output, B);
            writer.write_all(b"type \"cwd proof.txt\"\r").unwrap();
            read_until(&receive, &mut writer, &mut output, |bytes| {
                if pwsh {
                    followed_by(bytes, b"kortty-fixture-directory", B)
                } else {
                    occurrences(bytes, b"kortty-fixture-directory") != 0
                        && occurrences(bytes, B) > before
                }
            });
        }
        if bash {
            assert!(
                occurrences(&output, b"startup-verified") > 0,
                "{}",
                String::from_utf8_lossy(&output)
            );
            assert_eq!(
                occurrences(&output, b"login-verified") > 0,
                env::var("KORTTY_TEST_WINDOWS_BASH_FLAGS").as_deref() == Ok("-il"),
                "{}",
                String::from_utf8_lossy(&output)
            );
        }
        let before = occurrences(&output, B);
        writer
            .write_all(if bash {
                b"printf '%s-%s\\n' kortty first\r"
            } else if powershell {
                b"[Console]::WriteLine(('kortty-' + 'first')); $null = 1\r"
            } else {
                b"echo kortty-^first\r"
            })
            .unwrap();
        read_until(&receive, &mut writer, &mut output, |bytes| {
            if pwsh && enabled {
                followed_by(bytes, b"kortty-first", B)
            } else {
                bytes.windows(12).any(|window| window == b"kortty-first")
                    && (!enabled || occurrences(bytes, B) > before)
            }
        });
        let before = occurrences(&output, B);
        writer
            .write_all(if bash {
                b"false\r"
            } else {
                b"cmd.exe /d /c exit 7\r"
            })
            .unwrap();
        if enabled {
            read_until(&receive, &mut writer, &mut output, |bytes| {
                if pwsh {
                    followed_by(bytes, b"\x1b]133;D;1\x07", B)
                } else {
                    occurrences(bytes, B) > before
                }
            });
            assert!(
                occurrences(&output, A) >= 3,
                "{}",
                String::from_utf8_lossy(&output)
            );
            if bash {
                for marker in [
                    b"\x1b]133;C\x07".as_slice(),
                    b"\x1b]133;D;1\x07",
                    b"\x1b]7;file://",
                    b"/cwd%20proof%27\x07",
                ] {
                    assert!(
                        occurrences(&output, marker) > 0,
                        "missing {:?} in {}",
                        String::from_utf8_lossy(marker),
                        String::from_utf8_lossy(&output)
                    );
                }
            } else if powershell {
                assert!(
                    occurrences(&output, b"\x1b]7;file:///") > 0,
                    "{}",
                    String::from_utf8_lossy(&output)
                );
                if pwsh {
                    for marker in [
                        b"\x1b]133;C\x07".as_slice(),
                        b"\x1b]133;D;0\x07",
                        b"\x1b]133;D;1\x07",
                        b"/cwd%20proof\x07",
                    ] {
                        assert!(
                            occurrences(&output, marker) > 0,
                            "missing {:?} in {}",
                            String::from_utf8_lossy(marker),
                            String::from_utf8_lossy(&output)
                        );
                    }
                }
            } else {
                assert!(!output.windows(7).any(|w| w == b"\x1b]133;C"));
                assert!(!output.windows(7).any(|w| w == b"\x1b]133;D"));
            }
        } else {
            assert_eq!(occurrences(&output, A), 0);
            assert_eq!(occurrences(&output, B), 0);
        }
        writer.write_all(b"exit 0\r").unwrap();
        eprintln!(
            "native prompt {case:?} enabled={enabled}, A={}, B={}",
            occurrences(&output, A),
            occurrences(&output, B)
        );
    }));
    pty.shutdown().unwrap();
    drop(writer);
    reader.join().unwrap();
    if let Err(panic) = checked {
        std::panic::resume_unwind(panic);
    }
}

fn read_until(
    receive: &Receiver<Vec<u8>>,
    writer: &mut PtyWriter,
    output: &mut Vec<u8>,
    condition: impl Fn(&[u8]) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition(output) {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let bytes = receive.recv_timeout(remaining).unwrap_or_else(|error| {
            panic!(
                "native shell timeout {error}: {}",
                String::from_utf8_lossy(output)
            )
        });
        if bytes.windows(4).any(|part| part == b"\x1b[6n") {
            writer.write_all(b"\x1b[1;1R").unwrap();
        }
        output.extend(bytes);
        assert!(
            output.len() <= 1024 * 1024,
            "native shell output exceeded test bound"
        );
    }
}

fn occurrences(bytes: &[u8], needle: &[u8]) -> usize {
    bytes
        .windows(needle.len())
        .filter(|part| *part == needle)
        .count()
}

fn followed_by(bytes: &[u8], marker: &[u8], next: &[u8]) -> bool {
    bytes
        .windows(marker.len())
        .enumerate()
        .any(|(index, window)| {
            window == marker && occurrences(&bytes[index + marker.len()..], next) != 0
        })
}
