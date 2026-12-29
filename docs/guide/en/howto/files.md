---
title: Save, open and exchange files
area: howto
kind: howto
---

A design is one file that ends in .pcbcraft.

![The Files tab with the project summary and the New, Open, Save, Import and Export buttons.](shot:files-tab)

## Start, open and save

- {{ui:menu.file}}, then {{ui:menu.file.new}}, starts an empty design.
- {{ui:menu.file}}, then {{ui:menu.file.open}}, opens a design.
- {{ui:menu.file}}, then {{ui:menu.file.open_recent}}, lists designs you worked on.
- {{ui:menu.file}}, then {{ui:menu.file.save}}, writes the design. The first time, you choose where.
- {{ui:menu.file}}, then {{ui:menu.file.save_as}}, saves under a new name.
- {{ui:menu.file}}, then {{ui:menu.file.close}}, leaves a blank design. It asks first if you have unsaved changes.

In a browser, {{ui:menu.file.open}} picks a file and saving downloads it.

## Import

Choose {{ui:menu.file}}, then {{ui:libws.import}}.

![The Import page with board, schematic, drawing, symbol and footprint files.](shot:files-import)

Board and schematic files from other design tools are read in part. Check the result carefully.

## Export

Choose {{ui:menu.file}}, then {{ui:library.project_library.export}}.

![The Export page with bill of materials, pick and place, factory files and models.](shot:files-export)

{{ui:files.formats.more}} lists the rest. See [file formats](../reference/file-formats.md).

## Compare with an older design

1. Choose {{ui:menu.file}}, then {{ui:menu.file.compare}} to open {{ui:menu.file.compare.window}}.
2. {{ui:menu.file.compare.intro}}
3. In a browser, press {{ui:menu.file.compare.choose}} and pick the older file.
4. On the desktop, set {{ui:menu.file.compare.baseline}} (placeholder {{ui:menu.file.compare.baseline_hint}}) and press {{ui:menu.file.compare.run}}.
5. {{ui:menu.file.compare.legend}}
6. Press {{ui:menu.file.compare.show_report}} to open {{ui:menu.file.compare.report_window}} and list every change.
7. Press {{ui:menu.file.compare.stop}} to clear the highlights.

<!-- guide-coverage: {{ui:menu.file.compare.run.tip}} {{ui:menu.file.compare.show_report.tip}} {{ui:menu.file.compare.stop.tip}} {{ui:menu.file.compare.baseline.tip}} {{ui:menu.file.compare.report_empty}} -->

Added parts show in green and changed parts in amber. Removed items appear only in the text report.

## Take results out

- {{ui:menu.file.copy_picture}} copies a PNG picture you can paste into a document.
- It draws the schematic when you are on the {{ui:docks.workbench_tabs.schematic}} tab, and the board otherwise.
- {{ui:menu.file.generate_fabrication}} makes every out of date fabrication output again.
- It stays grey until you add outputs on the {{ui:docks.workbench_tabs.manufacture}} tab.
- {{ui:menu.file.project_settings}} opens the settings that travel with this design.

![The top of the window with the main menus and workbench tabs, with Schematic selected.](shot:start-tabs)
