package de.kortty.ui;

import java.nio.file.*;
import java.util.*;
import javax.imageio.ImageIO;

class MapSamples {
  public static void main(String[] args) throws Exception {
    var entries = new ArrayList<ConnectionMapLayout.Entry>();
    var nodes = new HashMap<String, ConnectionMapPdfWriter.MapNode>();
    var windows = ImageIO.read(Path.of("windows.png").toFile());
    var router = ImageIO.read(Path.of("router.png").toFile());
    for (var f :
        List.of(
            new String[] {"Backup", "backup.example"},
            new String[] {"Missing symbol", "missing.example"},
            new String[] {"Router", "router.example"},
            new String[] {"Ж Endpoint", "target.example"})) {
      entries.add(new ConnectionMapLayout.Entry(f[0], "", f[1], 22, "jump.example", 22, null));
      nodes.put(
          f[0],
          new ConnectionMapPdfWriter.MapNode(
              f[0],
              "operator@" + f[1],
              false,
              f[0].equals("Missing symbol") ? null : f[0].equals("Router") ? router : windows));
    }
    var labels =
        new ConnectionMapPdfWriter.Labels(
            "This computer",
            "Jump route",
            "Tunnel",
            "Teamwork",
            "External jump servers",
            "No folder");
    for (boolean land : List.of(true, false))
      ConnectionMapPdfWriter.write(
          Path.of(args[0], land ? "java-map.pdf" : "java-map-portrait.pdf"),
          new ConnectionMapPdfWriter.Request(
              "Staging connections",
              "All connections · 4 connections · 2026-12-05 08:12",
              land,
              entries,
              nodes,
              k -> k,
              k -> null,
              labels));
  }
}
