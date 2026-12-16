<!-- help-ids: format:color-scheme ; template: concept ; since: 0.1.0 -->
# Color scheme files

A color scheme is a whole set of interface and 3D view colors. You can
save your own in **Preferences > Display > Colors** and trade them with
other people as small XML files.

## Share a scheme

1. Set the colors the way you like them in **Preferences > Display >
   Colors** (or pick a scheme from the **Scheme** menu and change it).
2. Press **Export…** and choose where to save. The file name you type
   becomes the scheme's name when someone imports it.
3. Send the `.xml` file to whoever wants it.

## Use a scheme someone sent you

1. Press **Import…** in **Preferences > Display > Colors** and pick the
   file.
2. The scheme is added to the **Scheme** menu under its own name and
   switched on at once. If you already have a scheme with that name, the
   new one gets a number, like `Night (2)`; your own is never replaced.

Import also reads the `.json` files that older versions of Operandi
exported.

## What's in the file

```xml
<?xml version="1.0" encoding="UTF-8"?>
<OperandiColorScheme version="1" name="My Scheme">
  <color id="interface.panel" value="#2e333b"/>
  <color id="viewport.grid" value="#66707c"/>
</OperandiColorScheme>
```

- Each `color` line has the color's `id` and its `value` as a hex color
  (`#rrggbb`, the same numbers the color fields show).
- A color the file leaves out keeps Operandi's default. Colors that follow
  another one by default (such as **Curves**, which follows the wire
  color, and the colors that follow **Accent**) are left out unless you
  changed them, so they keep following after import.
- Colors this version of Operandi doesn't know, for example from a newer
  version, are skipped. The status line says how many.
- You can edit the file in any text editor.

## Related

- [Preferences](../panels/preferences.md)
