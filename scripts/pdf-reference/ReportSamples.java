package de.kortty.core;

import de.kortty.core.SnippetAnalysisReport.*;
import de.kortty.model.SavedAiChatMessage;
import java.nio.file.*;
import java.time.*;
import java.util.*;

class ReportSamples {
  public static void main(String[] args) throws Exception {
    LanguageManager.getInstance().setLocale(Locale.ENGLISH);
    Instant stamp = Instant.parse("2026-12-05T08:02:00Z");
    String before = "printf '%s\\n' \"$HOSTNAME\"\ndf -h /\n",
        after = before.replace("df -h /", "LC_ALL=C df -h /");
    var header =
        new Header(
            "Storage health check",
            "lab",
            "Shell",
            "Operations lab",
            "Sample model",
            List.of("Shell"),
            "en",
            "en",
            stamp,
            stamp.plusSeconds(120),
            "9142402b7561",
            false,
            1,
            1);
    var change = new Change("F1", "", "Use a consistent locale for the collector.");
    var finding =
        new Finding(
            "F1",
            "design",
            "maintainability",
            AnalysisSeverity.MEDIUM,
            "Medium",
            "Use a stable output format",
            "The current output is easy for an operator to read. A scheduled collector also needs"
                + " consistent column names.",
            "Set the output locale explicitly when passing disk usage to the collector.",
            2,
            true,
            FindingStatus.APPLIED,
            List.of(change),
            List.of(0),
            new Excerpt(1, 2, before.lines().toList()));
    var dep =
        new Dependency(
            "D1",
            "df",
            "runtime",
            "Reads filesystem capacity and usage.",
            "",
            false,
            FindingStatus.NOT_SELECTED,
            List.of());
    var apply =
        new ApplyResult(
            Outcome.ACCEPTED,
            false,
            stamp.plusSeconds(120),
            stamp.plusSeconds(124),
            "Operations lab",
            4,
            null,
            0,
            1,
            1,
            List.of(),
            List.of(),
            "",
            "",
            "",
            List.of(change),
            TextLineDiff.diff(before, after),
            List.of(List.of("F1")));
    var model =
        new SnippetAnalysisReport(
            Kind.POST_APPLY,
            header,
            "The script prints the host name and a human-readable report of root filesystem usage."
                + " It is suitable for the team's morning checks.",
            List.of(finding),
            List.of(dep),
            null,
            apply,
            null,
            new CodeSnapshot(before, "Shell"),
            new CodeSnapshot(after, "Shell"));
    var opts =
        new SnippetAnalysisExportService.ExportOptions(
            true, false, Locale.US, ZoneOffset.UTC, stamp.plusSeconds(600), null);
    try (var stream = Files.newOutputStream(Path.of(args[0], "java-analysis-post.pdf"))) {
      SnippetAnalysisPdfWriter.write(model, opts, null, stream);
    }
    var premain =
        new Header(
            "Storage health check",
            "lab",
            "Shell",
            "Operations lab",
            "Sample model",
            List.of("Shell"),
            "en",
            "en",
            stamp,
            null,
            "9142402b7561",
            false,
            0,
            0);
    var pref =
        new Finding(
            "F1",
            "design",
            "maintainability",
            AnalysisSeverity.MEDIUM,
            "Medium",
            finding.title(),
            finding.detail(),
            finding.recommendation(),
            2,
            true,
            null,
            List.of(),
            List.of(),
            new Excerpt(1, 2, before.lines().toList()));
    var pre =
        new SnippetAnalysisReport(
            Kind.PRE_APPLY,
            premain,
            model.summary(),
            List.of(pref),
            List.of(dep),
            null,
            null,
            null,
            new CodeSnapshot(before, "Shell"),
            null);
    try (var stream = Files.newOutputStream(Path.of(args[0], "java-analysis.pdf"))) {
      SnippetAnalysisPdfWriter.write(pre, opts, null, stream);
    }
    var rendered =
        Class.forName("de.kortty.core.SnippetAnalysisBatchExport$Rendered")
            .getDeclaredConstructors()[0];
    rendered.setAccessible(true);
    var combine =
        SnippetAnalysisBatchExport.class.getDeclaredMethod(
            "combinePdf",
            java.io.OutputStream.class,
            List.class,
            List.class,
            SnippetAnalysisExportService.ExportOptions.class);
    combine.setAccessible(true);
    var parts = new ArrayList<>();
    int i = 0;
    for (var m : List.of(pre, model)) {
      var entry =
          new SnippetAnalysisBatchExport.Item("s" + i, "Storage health check", m, "tools/network");
      var bytes =
          Files.readAllBytes(
              Path.of(args[0], i == 0 ? "java-analysis.pdf" : "java-analysis-post.pdf"));
      try (var pdf = org.apache.pdfbox.Loader.loadPDF(bytes)) {
        parts.add(
            rendered.newInstance(entry, i, "report.pdf", bytes, null, pdf.getNumberOfPages()));
      }
      i++;
    }
    for (int n : List.of(1, 38)) {
      var skipped = new ArrayList<SnippetAnalysisBatchExport.Skipped>();
      for (i = 1; i <= n; i++)
        skipped.add(
            new SnippetAnalysisBatchExport.Skipped(
                "skip" + i, String.format("Unanalysed snippet %02d", i)));
      try (var stream =
          Files.newOutputStream(
              Path.of(args[0], n == 1 ? "java-combined.pdf" : "java-combined-index.pdf"))) {
        combine.invoke(null, stream, parts, skipped, opts);
      }
    }
    javafx.application.Platform.startup(() -> {});
    javafx.application.Platform.setImplicitExit(false);
    try {
      parts.clear();
      i = 0;
      var rasterizer = SnippetAnalysisDiagramRasterizer.mermaid(2, Duration.ofSeconds(60));
      for (String shape : List.of("wide", "tall")) {
        var source = new StringBuilder("flowchart TD\n");
        if (shape.equals("wide")) {
          String[] labels = {"Start", "Read", "Write", "Check"};
          for (int n = 0; n < labels.length; n++)
            source.append("n" + n + "[\"" + labels[n] + "\"]\n");
          for (int n = 1; n < labels.length; n++) source.append("n0 --> n" + n + "\n");
        } else {
          for (int n = 0; n < 30; n++) source.append("n" + n + "[\"Check " + (n + 1) + "\"]\n");
          for (int n = 1; n < 30; n++) source.append("n" + (n - 1) + " --> n" + n + "\n");
        }
        var diag =
            new Diagram(
                source.toString(), de.kortty.model.SnippetDiagramType.LOGICAL_STRUCTURE, false, "");
        var raster = rasterizer.rasterize(diag);
        if (!raster.rendered())
          throw new IllegalStateException("Java flowchart: " + raster.outcome());
        var prem =
            new Header(
                "Storage health check",
                "lab",
                "Shell",
                "Operations lab",
                "Sample model",
                List.of("Shell"),
                "en",
                "en",
                stamp,
                null,
                "9142402b7561",
                false,
                0,
                0);
        var f =
            new Finding(
                "F1",
                "design",
                "maintainability",
                AnalysisSeverity.MEDIUM,
                "Medium",
                finding.title(),
                finding.detail(),
                finding.recommendation(),
                2,
                true,
                FindingStatus.NOT_SELECTED,
                List.of(),
                List.of(),
                new Excerpt(1, 2, before.lines().toList()));
        var rep =
            new SnippetAnalysisReport(
                Kind.PRE_APPLY,
                prem,
                model.summary(),
                List.of(f),
                List.of(dep),
                diag,
                null,
                null,
                new CodeSnapshot(before, "Shell"),
                null);
        var path = Path.of(args[0], "java-diagram-" + shape + ".pdf");
        int pages;
        try (var stream = Files.newOutputStream(path)) {
          pages = SnippetAnalysisPdfWriter.write(rep, opts, raster, stream);
        }
        var entry =
            new SnippetAnalysisBatchExport.Item(
                "s" + i, "Storage health check", rep, "tools/network");
        parts.add(
            rendered.newInstance(entry, i, "report.pdf", Files.readAllBytes(path), null, pages));
        i++;
      }
      try (var stream = Files.newOutputStream(Path.of(args[0], "java-combined-diagrams.pdf"))) {
        combine.invoke(null, stream, parts, List.of(), opts);
      }
    } finally {
      MermaidRenderService.dispose();
      javafx.application.Platform.exit();
    }
    for (int pairs : List.of(1, 6)) {
      List<SavedAiChatMessage> turns = new ArrayList<>();
      for (int k = 0; k < pairs; k++) {
        var qm = new SavedAiChatMessage();
        qm.setRole(SavedAiChatMessage.ROLE_USER);
        qm.setContent("Is there enough space for today's archive?");
        turns.add(qm);
        var am = new SavedAiChatMessage();
        am.setRole(SavedAiChatMessage.ROLE_ASSISTANT);
        am.setContent(
            "Yes. The staging volume has 52 GiB free. The next archive is expected to use 12"
                + " GiB.\n\n"
                + "| Volume | Free | Expected archive |\n"
                + "| --- | --- | --- |\n"
                + "| Staging | 52 GiB | 12 GiB |\n\n"
                + "```sh\n"
                + "df -h /\n"
                + "```");
        turns.add(am);
      }
      for (var mode : AiPdfExportOptions.LayoutMode.values()) {
        String slug = mode == AiPdfExportOptions.LayoutMode.REPORT ? "report" : "compact";
        var ctx2 =
            new AiChatExportContext(
                "Archive capacity review",
                LocalDateTime.ofInstant(stamp.plusSeconds(600), ZoneOffset.UTC),
                "Operations lab",
                turns.size());
        new AiChatExportService()
            .exportChat(
                Path.of(args[0], "java-" + slug + (pairs > 1 ? "-multi" : "") + ".pdf"),
                AiChatExportService.Format.PDF,
                turns,
                12,
                ctx2,
                new AiPdfExportOptions(mode, true, "Archive capacity review", null, null, true));
      }
    }
    for (String name : List.of("journal", "journal-multi")) {
      var xml = Path.of(args[1], name + ".xml");
      var dir = Files.createDirectories(Path.of("journals", name));
      Files.copy(xml, dir.resolve("journal.xml"));
      var service = new SessionJournalService();
      new SessionJournalExportService(service, new SessionJournalHtmlRenderer(service))
          .export(
              SessionJournalExportService.Format.PDF,
              dir,
              Path.of(args[0], "java-" + name + ".pdf"),
              SessionJournalExportService.Options.defaults());
    }
    List<SavedAiChatMessage> msgs = new ArrayList<>();
    for (String body :
        List.of(
            "Staging east · Completed · Capacity check completed\n52 GiB available",
            "Staging west · Completed · Capacity check completed\n43 GiB available",
            "AI comparison\nBoth staging nodes have sufficient capacity for the next archive.")) {
      var m = new SavedAiChatMessage();
      m.setRole(SavedAiChatMessage.ROLE_ASSISTANT);
      m.setContent(body);
      msgs.add(m);
    }
    var ctx =
        new AiChatExportContext(
            "Swarm report",
            LocalDateTime.ofInstant(stamp.plusSeconds(600), ZoneOffset.UTC),
            null,
            msgs.size());
    new AiChatExportService()
        .exportChat(
            Path.of(args[0], "java-swarm.pdf"),
            AiChatExportService.Format.PDF,
            msgs,
            12,
            ctx,
            AiPdfExportOptions.defaults("Swarm report"));
    new AiChatExportService()
        .exportChat(
            Path.of(args[0], "java-swarm-compact.pdf"),
            AiChatExportService.Format.PDF,
            msgs,
            12,
            ctx,
            new AiPdfExportOptions(
                AiPdfExportOptions.LayoutMode.COMPACT, true, "Swarm report", null, null, true));
    var aa =
        new TerminalAgentActivityExportService.Activity(
            "root",
            null,
            null,
            "Root filesystem",
            "",
            "The 80 GiB volume has 52 GiB available.",
            null,
            0);
    var ab =
        new TerminalAgentActivityExportService.Activity(
            "estimate",
            null,
            null,
            "Archive estimate",
            "",
            "The expected archive is 12 GiB. No cleanup is required.",
            null,
            0);
    for (int n : List.of(1, 4)) {
      var runs = new ArrayList<TerminalAgentActivityExportService.Run>();
      for (i = 1; i <= n; i++)
        runs.add(
            new TerminalAgentActivityExportService.Run(
                "Run " + i + " · staging.example.test · Read only · Completed",
                "Check free space before the archive.",
                "",
                "Operations lab",
                "Sample model",
                "",
                LocalDateTime.ofInstant(stamp, ZoneOffset.UTC),
                LocalDateTime.ofInstant(stamp.plusSeconds(18), ZoneOffset.UTC),
                18,
                false,
                0,
                List.of(aa, ab)));
      new TerminalAgentActivityExportService()
          .export(
              Path.of(args[0], n == 1 ? "java-activity.pdf" : "java-activity-combined.pdf"),
              TerminalAgentActivityExportService.Format.PDF,
              new TerminalAgentActivityExportService.ExportDocument(
                  "Terminal AI Agent activity",
                  LocalDateTime.ofInstant(stamp.plusSeconds(600), ZoneOffset.UTC),
                  runs));
    }
  }
}
