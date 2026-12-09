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
