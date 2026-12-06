# DBF format research notes

These notes document experiments performed with original xBase applications in emulated DOS and Windows environments. They describe observed behavior, not a normative specification. Findings apply to the tested versions and configurations; untested behavior is identified explicitly.

## Text Encoding

### Experimental method

Create a DBF containing one character field, `TEXT C(10)`, and one record:

```xbase
APPEND BLANK
REPLACE TEXT WITH CHR(130) + CHR(155)
? TEXT
? ASC(SUBSTR(TEXT, 2, 1))
USE
```

Inspect the resulting file in a hex editor. In these single-field fixtures, the header is 65 bytes long, the record starts at `0x41`, and its first byte is the deletion marker (`0x20`). The character data starts at `0x42`.

The test bytes are `82 9B` (hexadecimal). They distinguish several encodings:

| Encoding | `0x82` | `0x9B` |
| --- | --- | --- |
| CP437 | é | ¢ |
| CP850 | é | ø |
| Windows-1252 | ‚ | › |

Byte `0x1D` is examined as a potential language driver or code page identifier. Its meaning must not be assumed to be universal across dialects.

### dBASE III Plus and dBASE IV for DOS

Earlier experiments with dBASE III Plus found a zero at `0x1D`. No reliable encoding declaration was established for that version.

Experiments with dBASE IV 1.0 and 2.0 showed that the same stored bytes could be displayed differently depending on the DOS code page. In the 2.0 experiments, separate installations configured for CP437 and CP850 produced the same reported header identifier despite the different code pages. Opening the CP437 fixture under CP850 displayed `éø` rather than `é¢`.

Changing the date format in dBASE IV 1.0 did not establish any connection to text encoding. The 2.0 installer offered code page choices, but those choices did not establish a reliable per-table encoding marker in our tests.

The exact header bytes from the earlier DOS dBASE experiments should be rechecked against the original fixtures before publishing an identifier mapping. These observations are retained from the earlier experiment discussion, not a fresh inspection of those files.

### Visual dBASE 5 for Windows

Visual dBASE uses the Borland Database Engine (BDE). Its configuration utility exposes a `LANGDRIVER` setting for the DBASE driver, described as controlling table creation, sorting and collation. The tested table level was 5.

The following identifiers were observed directly in the hex dumps:

| Fixture | BDE language driver | Byte `0x1D` | Stored bytes | Interpretation |
| --- | --- | --- | --- | --- |
| `WIN437.DBF` (originally `TESTWIN.DBF`) | dBASE ENU cp437 | `0x1B` | `82 9B` | é¢ |
| `WIN850.DBF` (originally `TEST850.DBF`) | dBASE ENG cp850 | `0x37` | `82 9B` | éø |
| `WINANSI.DBF` | 'WEurope' ANSI | `0x58` | `82 9B` | ‚› (consistent with Windows-1252) |

The command window displayed `é¢` when the CP850 table was initially created, whereas the table browser displayed `éø`. The command window therefore should not be treated as the sole authority for the table's encoding.

With BDE still configured for ENG CP850, browsing `WIN437.DBF` displayed `é¢`, while browsing `WIN850.DBF` displayed `éø`. This is evidence that the table browser respects per-table encoding information rather than simply applying the current default language driver to every table.

The BDE offers multiple language drivers for the same code page (for example, English and German CP437). A language driver identifier is therefore not necessarily equivalent to a code page identifier: it may also convey collation information. 

#### Additional BDE language driver mappings

To isolate the identifier from record data, empty tables with a single `TEXT C(10)` field were created after selecting each language driver. Hiew 6.50 was used to inspect byte `0x1D`. The new fixtures have a 65-byte header, zero records and a trailing `0x1A`.

| Language | CP437 | CP850 | XOR mask (437 to 850) |
| --- | --- | --- | --- |
| English (see driver naming caveat below) | `0x1B` | `0x37` | `0x2C` |
| German (DEU) | `0x0F` | `0x10` | `0x1F` |
| Spanish (ESP) | `0x18` | `0x14` | `0x0C` |
| French (FRA) | `0x0D` | `0x0E` | `0x03` |

Western European ANSI uses `0x58`, as observed in `WINANSI.DBF`.

The new fixtures are `ENU_850.DBF`, `DEU_437.DBF`, `DEU_850.DBF`, `ESP_437.DBF`, `ESP_850.DBF`, `FRA_437.DBF` and `FRA_850.DBF`. The English CP850 fixture was named ENU_850, while the earlier BDE setting was recorded as ENG cp850; the exact driver label should be rechecked before treating ENU and ENG as interchangeable.

Independent language and code page bitfields would produce the same XOR mask for a given code page change. The German, Spanish and French pairs produce different masks, rejecting that hypothesis even without the English pair. Treat the byte as an enumerated language driver identifier and resolve its encoding through a lookup table. Preserve the original identifier because different drivers sharing an encoding may have different collation rules; those rules have not yet been experimentally verified. The additional empty fixtures verify the driver identifiers, not the full character mappings.

### FoxPro for DOS

#### FoxPro 1.0, 2.0 and 2.5

| Version | DOS code page | Configuration | Byte `0x1D` | Stored bytes | Display |
| --- | --- | --- | --- | --- | --- |
| 1.0 | CP437 | Default | `0x00` | `82 9B` | é¢ |
| 1.0 | CP850 | Default | `0x00` | `82 9B` | éø |
| 2.0 | CP437 | Default | `0x00` | `82 9B` | é¢ |
| 2.0 | CP850 | Default | `0x00` | `82 9B` | éø |
| 2.5 | CP437 | Default | `0x00` | `82 9B` | é¢ |
| 2.5 | CP437 | `CODEPAGE=AUTO` | `0x00` | `82 9B` | é¢ |

The CP437 and CP850 FoxPro 2.0 fixtures have identical displayed hex dumps. The FoxPro 1.0 CP437 fixture also displayed `éø` when opened under CP850, with `ASC()` returning 155.

FoxPro 2.5 did not recognize `CPCURRENT()`, `CPDBF()` or `SET COLLATE TO "GENERAL"`. Adding `CODEPAGE=AUTO` did not cause the tested 2.5 installation to write a nonzero identifier.

These experiments provide no reliable way to infer the encoding of these files from their contents alone. They do not prove that every release or localized build lacks encoding support.

#### FoxPro 2.6

`SET COLLATE TO "GENERAL"` initially produced a message instructing the user to set `CODEPAGE=AUTO` in `CONFIG.FP` and restart FoxPro.

Create `CONFIG.FP` with:

```ini
CODEPAGE=AUTO
```

Start FoxPro with:

```dos
FOXPRO -CCONFIG.FP
```

There must be no space between `-C` and the filename in the tested invocation. With this configuration, `SET COLLATE TO "GENERAL"` worked. `CPCURRENT()` was not recognized before enabling the configuration; its availability afterwards has not been established.

| Fixture | DOS code page | Byte `0x1D` | Stored bytes | Display | Second character `ASC()` |
| --- | --- | --- | --- | --- | --- |
| `FOX26_43.DBF` | CP437 | `0x01` | `82 9B` | é¢ | 155 |
| `FOX26_85.DBF` | CP850 | `0x02` | `82 9B` | éø | 155 |

The two hex dumps differ only at `0x1D`. FoxPro 2.6 is the first tested DOS FoxPro version to write a nonzero code page identifier. The default 2.6 file creation behavior without `CODEPAGE=AUTO` has not been tested.

#### Automatic code page translation

Copy `FOX26_43.DBF` to the CP850 machine running FoxPro 2.6 with `CODEPAGE=AUTO`:

```xbase
USE FOX26_43
? TEXT
? ASC(SUBSTR(TEXT, 2, 1))
```

Observed output: `é¢` and `189`.

| Representation | Encoding | Bytes |
| --- | --- | --- |
| Original DBF fixture | CP437 | `82 9B` |
| Runtime character value | CP850 | `82 BD` |

The value 189 (`0xBD`) represents `¢` in CP850. This confirms automatic translation of the tested character when accessing the table, not merely a different display font.

Whether opening and closing the table leaves its original header and record bytes unchanged remains to be verified by inspecting the copied file after closing it.

### FoxPro 2.6 for Windows

With the default configuration, the test table contained `0x00` at offset `0x1D`. Adding `CODEPAGE=AUTO` to the existing `CONFIG.FPW` and restarting produced `0x03` at that offset in a newly created table. Both fixtures stored `82 9B` unchanged. The command window displayed `é¢` and `ASC()` returned 155 in both tests.

### Windows fonts and character rendering

In the ANSI fixtures, both Visual dBASE 5 and FoxPro 2.6 for Windows initially displayed placeholder-like vertical bars in the table browser. Changing the FoxPro browser font using `BROWSE FONT` displayed the expected Windows-1252 characters `‚›` (U+201A and U+203A). The exact successful font was not recorded.

Visual dBASE 5 rejected `BROWSE FONT "Arial", 12`. A similar font limitation is suspected but remains unconfirmed in that application.

These observations distinguish stored encoding from runtime character values and font rendering. Display alone is not a reliable way to identify a DBF encoding.

### Verified identifier mappings

| Dialect / producer | Identifier at `0x1D` | Encoding |
| --- | --- | --- |
| FoxPro 2.6 | `0x01` | CP437 |
| FoxPro 2.6 | `0x02` | CP850 |
| FoxPro 2.6 for Windows | `0x03` | Windows-1252 (tested characters) |
| Visual dBASE 5 / BDE | `0x0D` | CP437 (FRA) |
| Visual dBASE 5 / BDE | `0x0E` | CP850 (FRA) |
| Visual dBASE 5 / BDE | `0x0F` | CP437 (DEU) |
| Visual dBASE 5 / BDE | `0x10` | CP850 (DEU) |
| Visual dBASE 5 / BDE | `0x14` | CP850 (ESP) |
| Visual dBASE 5 / BDE | `0x18` | CP437 (ESP) |
| Visual dBASE 5 / BDE | `0x1B` | CP437 (ENU) |
| Visual dBASE 5 / BDE | `0x37` | CP850 (ENG) |
| Visual dBASE 5 / BDE | `0x58` | Western European ANSI (consistent with Windows-1252) |

A zero identifier does not establish ASCII, CP437 or any other particular encoding. The ANSI mapping should be tested with additional distinguishing characters before treating the full mapping as verified.

### Implications for the Rust reader

- Preserve the raw header identifier, including zero and unknown values.
- Allow the caller to explicitly specify or override the text encoding.
- Do not infer the encoding solely from the DBF version byte: all the simple fixtures above use `0x03`.
- Decode stored character bytes directly to Unicode using the resolved table encoding. Do not reproduce DOS runtime code page conversion unless emulating that runtime is an explicit goal.
- Resolve known language driver identifiers through a lookup table rather than independent bitmasks.
- Keep encoding separate from collation. Decoding text does not establish historical sorting or index comparison rules.
- Avoid silently assuming UTF-8 for legacy character data.
- Retain real application-generated fixtures for regression tests.

### Further experiments

- Reinspect `FOX26_43.DBF` after opening and closing it under CP850.
- Test the reverse translation (CP850 table under CP437), including characters not representable in CP437.
- Test FoxPro 2.6 for DOS without `CODEPAGE=AUTO`, and opening an older unmarked table with it enabled.
- Test Visual FoxPro.
- Recheck earlier DOS dBASE header bytes and investigate their language driver configuration.
- Verify additional BDE language drivers and the Windows-1252 mapping.
- Investigate whether memo text and field names follow the same encoding rules.
- Investigate collation separately using accented characters and persisted index keys.
