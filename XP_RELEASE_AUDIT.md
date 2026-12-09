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
