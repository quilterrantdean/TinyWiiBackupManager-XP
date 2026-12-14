# Windows XP x86 release review

Target: XP SP3 x86, Pentium 4 Prescott (SSE3, no SSE4/AVX). The build uses
Rust 1.100, i686 win7 MSVC target with rebuilt std, VC-LTL and YY-Thunks,
MSVC link.exe, `target-cpu=prescott`, static CRT, LTO and tiny-skia.

## Findings and fixes

- An actual XP dump showed async-io's IOCP reactor failing to initialise because
  `NtCancelIoFileEx` is absent. XP uses iced's Tokio executor; the independent
  `smol::spawn` logging path is disabled in that build. Runtime behaviour beyond
  the tested start/menu paths still requires XP testing.
- The modern COM folder picker did not open on XP. The XP build uses the XP
  shell folder picker on a dedicated STA thread (confirmed by the user).
- The modern file open/save dialogs also target newer Windows. The XP build uses
  common dialogs; multiselect, Unicode, extension and overwrite handling need
  testing on the target system.
- OSC suppressed download failures and displayed a missing cache error instead.
  It now reports the underlying error if no valid cache exists, uses stale cache
  when offline and validates a download before replacing it. The XP build uses
  Rustls and embedded public roots instead of XP SChannel. The online smoke test
  is performed on the Windows build runner, not XP; TLS must still be tested on XP.
- Scrub used to remove the original before renaming the replacement. It now
  preserves a backup and attempts recovery if installation fails. Conversion and
  export now refuse an output that identifies an input file (including hard links).
  Import also checks all existing destination files against every opened input part.
  These changes do not make every operation transactional; failures can still
  leave partial output files or temporary directories.
- Fixed uppercase GCZ detection and a zero-worker fallback when CPU detection fails.

## Release gates still outstanding

- Run the new build on the actual XP system: OSC download, retries and offline
  cache, selecting one/multiple files, save/overwrite, import/export, conversion,
  scrub, FAT32 splitting, homebrew, covers and wiiload.
- Check CPU instruction compatibility during real game conversion and TLS use;
  some native dependencies use runtime CPU dispatch. No exhaustive instruction
  audit or benchmark on Prescott has been performed.
- Validate operation on 32-bit memory limits and large games; downloads and some
  conversions can consume substantial memory. Back up games before destructive
  operations. ZIP import and extraction are not comprehensively audited here.
- The import check is a short denylist, not a complete XP API proof. Modern TLS
  requires a correct system clock; embedded public roots do not trust private CAs.

The Actions executable is experimental until these tests pass. No claim is made
that every source line, external dependency, API or feature has been audited.

## Further data-safety review (in progress)

- Scrubbing now retains the entire original game directory as a `TWBM BACKUP` sibling, including additional discs and auxiliary files. Verify the replacement and remove the backup manually; a failed conversion may leave a `SCRUB` directory for inspection.
- Path normalization checks for existing destinations, skips unrecognized layouts, and rejects recognized split sets. Other renames are not transactional and the destination check is not atomic against concurrent changes. Back up the drive before using this tool.
- Import validates the output format and creates output parts exclusively; it is still not transactional and can leave newly created partial files on failure. Multipart source removal is refused to avoid corrupting the source set.
- ZIP extraction and downloads can consume substantial disk or memory. Extraction failure can leave partial results; archive handling and third-party code have not received an exhaustive security audit. Use trusted inputs and backups.
- These notes do not certify a line-by-line review of every source file and dependency. Tests on a modern Windows runner, static PE import inspection and confirmed XP startup/drive selection do not establish correctness of all paths or HTTPS on XP. Real XP testing of import/export, split files, scrub recovery, downloads, updates and homebrew remains necessary.

### Subsequent safeguards

- Game import creates each part exclusively and refuses existing files, including later parts. Conversion/scrub always finalize and sync split output even when no header rewrite is needed. A failed import can still leave newly created partial files; remove them after checking the error.
- When source removal is selected, multipart imports are rejected rather than deleting only the first part. The path-normalization tool rejects recognized split sets rather than potentially moving only some parts. Other unusual or incomplete split layouts still need manual inspection.
- Homebrew and downloaded ZIP extraction now reject declared expanded sizes above 2 GiB, omit symlinks and check header consistency. Game ZIP temporary extraction is capped at 16 GiB. HTTP response bodies are capped at 128 MiB but are still buffered in memory before extraction, and some consumers make additional copies. Extraction can overwrite existing non-source files and is not transactional.
- Homebrew import checks extracted file destinations against all selected source archives; WiiLoad excludes sibling-prefix paths and rejects unsafe ZIP paths and symlinks. OSC slugs used as icon filenames are restricted to safe characters.
- No concurrent-writer guarantees are made for directory renames or ZIP extraction; do not modify the drive concurrently. Keep independent backups, especially before import, cleanup, homebrew installation or scrub.
- Unknown filesystems now use the conservative 4 GiB splitting policy. SHA-1 and update-partition inspection use all detected split parts, as export/import already did. Correctness on unusual or missing-part layouts remains to be checked with real game images.

## Review scope and target validation checklist

The safety review covered the main game input/output, split reading, scrub,
path normalization, homebrew/ZIP, HTTP/OSC, updates, WiiLoad, XP dialogs,
configuration, GUI operation dispatch and drive filesystem policy. Targeted
regression tests run in the Windows XP workflow. It is not an exhaustive
line-by-line review of every GUI widget or of third-party dependencies. Cargo
lockfile checksums and the newly pinned SHA-256 values for the downloaded VC-LTL
and XP YY-Thunks assets improve build-input integrity, but do not establish
that these dependencies are free of defects.

Additional safeguards: drive-modifying GUI operations are serialized while
tracked operations run, stale disc-information results are tied to the selected
game, and settings are written in message order via a temporary file. Split
copying detects a truncated part and gaps followed by another part; a missing
final part cannot in general be inferred. WiiLoad rebuilding is limited to
128 MiB of unpacked data. This may reject larger homebrew archives.

Before treating the release as production-ready, on the actual XP SP3 Prescott
machine and a **disposable backup drive**, verify:

1. Portable configuration persists on restart; drive selection and Wii/GC filters
   work; file dialogs handle multiselect, Unicode, cancellation and overwrite.
2. Import and compare a known single-file and FAT32 split image; test an incomplete
   split and full destination. Verify the originals, failure messages and cleanup.
3. Export and convert, compare hashes, and check all output parts. Scrub a copy,
   verify the result and confirm the full original backup is intact.
4. Install homebrew and test WiiLoad, OSC online/offline and refresh, covers,
   update checks and HTTPS with the XP clock correct. ZIP extraction can overwrite
   existing files and is not transactional; back up the drive first.
5. Exercise overlapping operations, insufficient space and unplugged drives;
   measure memory, CPU and runtime on Prescott. External processes are not locked
   out, and no power-loss/atomicity guarantee is made.
