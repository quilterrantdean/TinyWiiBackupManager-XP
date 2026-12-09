use anyhow::{Context, Result, anyhow};
use nod::{
    common::Format,
    read::{DiscOptions, DiscReader},
    write::{DiscWriter, FormatOptions, ProcessOptions, ScrubLevel},
};
use split_read::SharedSplitFileReader;
use crate::safe_split_writer::SafeSplitWriter;
use std::{
    ffi::OsStr,
    fs,
    io::{BufWriter, Write},
    path::Path,
};
use twbm_common::config_contents::ConfigContents;

use crate::{
    OPTIMAL_THREADS,
    disc_stream::SplitFileDiscStream,
    game::Game,
    import::{BUF_SIZE, SPLIT_SIZE, get_filename},
    multi_disc::open_multi_disc_files,
};

pub fn scrub_game(
    game: &Game,
    config: &ConfigContents,
    has_4gib_filesize_limit: bool,
    send_progress: impl Fn(String),
) -> Result<String> {
    let disc_path = game.get_disc_path().context("disc not found")?;

    let game_dir_name = game
        .path()
        .file_name()
        .and_then(OsStr::to_str)
        .context("invalid path")?;

    let tmp_game_dir_name = format!("{game_dir_name} SCRUB");
    let tmp_game_dir = game.path().with_file_name(tmp_game_dir_name);
    fs::create_dir(&tmp_game_dir)?;

    let format_opts = FormatOptions::new(Format::Wbfs);

    let process_opts = ProcessOptions {
        processor_threads: OPTIMAL_THREADS.processor,
        scrub: ScrubLevel::UpdatePartition,
        digest_crc32: true,
        digest_md5: false,
        digest_sha1: true,
        digest_xxh64: true,
    };

    {
        let must_split = config.always_split || has_4gib_filesize_limit;
        let split_size = must_split.then_some(SPLIT_SIZE);

        let disc_reader = {
            let disc_opts = DiscOptions {
                preloader_threads: OPTIMAL_THREADS.preloader,
                ..Default::default()
            };

            let disc_files = open_multi_disc_files(&disc_path)?;
            let disc_files_reader = SharedSplitFileReader::new(disc_files)?;
            DiscReader::new_stream(Box::new(SplitFileDiscStream(disc_files_reader)), &disc_opts)?
        };

        let disc_writer = DiscWriter::new(disc_reader, &format_opts)?;

        let out_writer = SafeSplitWriter::create(
            &tmp_game_dir,
            |part| get_filename(game.id(), true, part, 0, "wbfs", "iso", must_split),
            split_size,
        )?;
        let mut out_writer = BufWriter::with_capacity(BUF_SIZE, out_writer);

        let mut prev_percentage = 100;
        let finalization = disc_writer.process(
            |data, progress, total| {
                out_writer.write_all(&data)?;

                let progress_percentage = progress * 100 / total;
                if progress_percentage != prev_percentage {
                    send_progress(format!(
                        "Scrubbing {}  {progress_percentage:02}%",
                        game.title()
                    ));

                    prev_percentage = progress_percentage;
                }

                Ok(())
            },
            &process_opts,
        )?;

        let out_writer = out_writer
            .into_inner()
            .map_err(|_| anyhow!("Failed to flush BufWriter"))?;

        let header = (!finalization.header.is_empty()).then_some(finalization.header.as_slice());
        out_writer.finalize(header)?;
    }

    let backup = replace_game_dir(game.path(), &tmp_game_dir)?;

    Ok(format!("Scrubbed {}. Original preserved at {}; remove it manually after verifying the result", game.title(), backup.display()))
}

// Never delete the original before the completed output is in place. If the
// second rename fails, restore the original; if restoration also fails, leave
// both directories intact and report their locations for manual recovery.
fn replace_game_dir(original: &Path, replacement: &Path) -> Result<std::path::PathBuf> {
    let name = original.file_name().context("invalid game directory")?;
    let mut backup_name = name.to_os_string();
    backup_name.push(" TWBM BACKUP");
    let backup = original.with_file_name(backup_name);
    if backup.exists() {
        anyhow::bail!("Backup already exists: {}", backup.display());
    }
    fs::rename(original, &backup).context("Could not preserve original game")?;
    if let Err(error) = fs::rename(replacement, original) {
        if let Err(restore) = fs::rename(&backup, original) {
            anyhow::bail!("Could not install scrubbed game ({error}) or restore original ({restore}). Original: {}; new output: {}", backup.display(), replacement.display());
        }
        return Err(error).context("Could not install scrubbed game; original restored");
    }
    // The original directory can contain extra discs, artwork or other user
    // files. Keep it intact until the user has verified the replacement.
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_original_when_replacement_is_missing() {
        let root = tempfile::tempdir().unwrap();
        let original = root.path().join("game");
        fs::create_dir(&original).unwrap();
        fs::write(original.join("original"), b"data").unwrap();
        assert!(replace_game_dir(&original, &root.path().join("missing")).is_err());
        assert_eq!(fs::read(original.join("original")).unwrap(), b"data");
    }
    #[test]
    fn refuses_to_overwrite_existing_backup() {
        let root = tempfile::tempdir().unwrap();
        let original = root.path().join("game");
        let backup = root.path().join("game TWBM BACKUP");
        let replacement = root.path().join("new");
        fs::create_dir(&original).unwrap();
        fs::create_dir(&backup).unwrap();
        fs::create_dir(&replacement).unwrap();
        assert!(replace_game_dir(&original, &replacement).is_err());
        assert!(original.exists() && backup.exists() && replacement.exists());
    }
    #[test]
    fn successful_replacement_preserves_every_original_file() {
        let root = tempfile::tempdir().unwrap();
        let original = root.path().join("game");
        let replacement = root.path().join("new");
        fs::create_dir(&original).unwrap();
        fs::create_dir(&replacement).unwrap();
        fs::write(original.join("other-file"), b"original data").unwrap();
        fs::write(replacement.join("game.wbfs"), b"new data").unwrap();
        let backup = replace_game_dir(&original, &replacement).unwrap();
        assert_eq!(fs::read(backup.join("other-file")).unwrap(), b"original data");
        assert_eq!(fs::read(original.join("game.wbfs")).unwrap(), b"new data");
    }

}
