use super::*;

struct Scratch(std::path::PathBuf);
impl Scratch {
    fn path(ext: &str) -> Self {
        Self(std::env::temp_dir().join(format!(
            "acoustickitty-test-{}-{}.{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed),
            ext
        )))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn fixture() -> Result<(Session, Vec<Clip>)> {
    let mut session = Session::default();
    for id in [1, 2, 3] {
        let mut t = Take::new(id, format!("Test take {id}"))?;
        // Tiny distinct frame markers, used only for byte-level tests.
        let i = id as i16 * 10;
        t.append(&[i, -i, i + 1, -1, i + 2, -2, i + 3, -3, i + 4, -4])?;
        session.takes.insert(id, t);
    }
    Ok((
        session,
        vec![
            Clip { id: 2, a: 1, b: 3 },
            Clip { id: 1, a: 3, b: 5 },
            Clip { id: 2, a: 4, b: 5 },
        ],
    ))
}

#[test]
fn crossing_cuts_and_high_resolution_peaks() -> Result<()> {
    let (s, c) = fixture()?;
    assert_eq!(s.validate(&c)?, 5);
    let mut buf = [0; 8];
    s.render(&c, 1, &mut buf)?;
    assert_eq!(buf, [22, -2, 13, -3, 14, -4, 24, -4]);
    let data = STANDARD.decode(s.detail(&c, 2)?)?;
    let expected: [i16; 8] = [21, 22, -2, -1, 13, 24, -4, -3];
    assert_eq!(&data[..], bytemuck::cast_slice::<i16, u8>(&expected));
    assert!(s.render(&c, 2, &mut buf).is_err());
    assert!(s.detail(&c, 0).is_err());
    Ok(())
}

#[test]
fn parallel_waveform_and_playback_reads_keep_independent_offsets() -> Result<()> {
    use std::{sync::Barrier, thread};

    // A detail request crosses several 64 KiB read boundaries, while the
    // playback reader moves between nonsequential offsets of the same file.
    let data: Vec<i16> = (0..120_000).map(|n| (n % 31777) as i16).collect();
    let mut take = Take::new(1, "Fixture".into())?;
    take.append(&data)?;
    let mut session = Session::default();
    session.takes.insert(1, take);
    let clips = [Clip {
        id: 1,
        a: 47,
        b: 59_000,
    }];
    let expected = session.detail(&clips, 1000)?;
    let barrier = Barrier::new(2);
    thread::scope(|scope| -> Result<()> {
        let worker = scope.spawn(|| -> Result<()> {
            barrier.wait();
            for _ in 0..32 {
                assert_eq!(session.detail(&clips, 1000)?, expected);
            }
            Ok(())
        });
        let mut packet = [0; 960];
        barrier.wait();
        for n in 0..1024 {
            let frame = (n * 8533) % 58_000;
            session.render(&clips, frame, &mut packet)?;
            let start = (frame + clips[0].a) as usize * 2;
            assert_eq!(packet, data[start..start + packet.len()]);
        }
        worker.join().unwrap()
    })
}
#[test]
fn incremental_peak_blocks_include_partial_tail() -> Result<()> {
    let mut peaks = Peaks::default();
    peaks.push(&[0; BLOCK * 2 - 2]);
    assert!(peaks.drain().is_empty());
    peaks.push(&[-4, 12, 7, -1, 3, 1]);
    assert_eq!(peaks.data, [[-4, 0, 0, 12]]);
    let _ = peaks.drain();
    peaks.push(&[8, -4]);
    peaks.finish();
    peaks.finish();
    assert_eq!(peaks.data, [[3, 8, -4, 1]]);
    Ok(())
}

#[test]
fn project_preserves_handles_and_wav_flattens_clips() -> Result<()> {
    let project = Scratch::path("sdeck");
    let wav = Scratch::path("wav");
    let (mut session, original) = fixture()?;
    session.export(&original, &project.0, Some(History::default()))?;
    drop(session);
    let (mut loaded, clips, _) = Session::open(&project.0)?;
    assert_eq!(clips, original);
    assert_eq!(loaded.takes.len(), 2);
    assert_eq!(loaded.takes[&1].info.frames, 5);
    assert_eq!(loaded.takes[&2].info.name, "Test take 2");
    let mut original_take = [0; 10];
    loaded.render(&[Clip { id: 2, a: 0, b: 5 }], 0, &mut original_take)?;
    assert_eq!(original_take, [20, -20, 21, -1, 22, -2, 23, -3, 24, -4]);
    loaded.export(&clips, &wav.0, None)?;
    let (flat, one, history) = Session::open(&wav.0)?;
    assert_eq!(history, History::default());
    assert_eq!(one, vec![Clip { id: 1, a: 0, b: 5 }]);
    let mut result = [0; 10];
    flat.render(&one, 0, &mut result)?;
    assert_eq!(result, [21, -1, 22, -2, 13, -3, 14, -4, 24, -4]);
    let bytes = fs::read(&wav.0)?;
    assert_eq!(bytes.len(), 64);
    assert_eq!(bytes[4..8], 56u32.to_le_bytes());
    assert_eq!(bytes[24..28], 48000u32.to_le_bytes());
    assert_eq!(bytes[40..44], 20u32.to_le_bytes());
    assert_eq!(&bytes[44..], bytemuck::cast_slice::<i16, u8>(&result));
    Ok(())
}

#[test]
fn refuses_invalid_spans_and_truncated_files_without_overwriting() -> Result<()> {
    let (mut s, c) = fixture()?;
    for bad in [
        Clip { id: 2, a: 5, b: 5 },
        Clip { id: 2, a: 0, b: 6 },
        Clip { id: 4, a: 0, b: 1 },
        Clip { id: 1, a: 2, b: 1 },
    ] {
        assert!(s.validate(&[bad]).is_err());
    }
    let target = Scratch::path("wav");
    for project in [true, false] {
        s.export(&c, &target.0, project.then(History::default))?;
        let bytes = fs::read(&target.0)?;
        assert!(
            atomic_file(&target.0, |out| {
                out.write_all(b"partial")?;
                anyhow::bail!("test write failure")
            })
            .is_err()
        );
        assert_eq!(fs::read(&target.0)?, bytes);
        fs::write(&target.0, &bytes[..bytes.len() - 1])?;
        assert!(Session::open(&target.0).is_err());
    }
    Ok(())
}

fn history_fixture() -> History {
    let saved = |id| Snapshot {
        clips: vec![Clip { id, a: 0, b: 5 }],
        view: View {
            cursor: 2,
            a: 1,
            b: 4,
            begin: 1,
            span: 4,
        },
    };
    History {
        current: View::default(),
        undo: vec![
            Snapshot {
                clips: vec![],
                view: View::default(),
            },
            saved(1),
            saved(1),
        ],
        redo: vec![saved(3)],
    }
}

#[test]
fn only_history_references_removed_takes_and_each_is_saved_once() -> Result<()> {
    let project = Scratch::path("sdeck");
    let wav = Scratch::path("wav");
    let (mut session, _) = fixture()?;
    let current = vec![Clip { id: 2, a: 1, b: 4 }];
    session.export(&current, &project.0, Some(history_fixture()))?;
    drop(session);
    let raw = fs::read(&project.0)?;
    let len = u32::from_le_bytes(raw[8..12].try_into()?) as usize;
    assert_eq!(raw.len(), 12 + len + 3 * 5 * 4);
    let (mut loaded, clips, history) = Session::open(&project.0)?;
    assert_eq!(clips, current);
    assert_eq!(history, history_fixture());
    for (snapshot, marker) in [(&history.undo[2], 10), (&history.redo[0], 30)] {
        let mut buf = [0; 2];
        loaded.render(&snapshot.clips, 0, &mut buf)?;
        assert_eq!(buf, [marker, -marker]);
    }
    loaded.export(&clips, &wav.0, None)?;
    assert_eq!(fs::metadata(&wav.0)?.len(), 44 + 3 * 4);

    // Empty timelines are valid only when the user can undo or redo to audio.
    loaded.export(&[], &project.0, Some(history))?;
    let (mut again, empty, saved) = Session::open(&project.0)?;
    assert!(empty.is_empty());
    assert_eq!(saved, history_fixture());
    assert_eq!(again.takes.keys().copied().collect::<Vec<_>>(), [1, 3]);
    assert!(again.export(&[], &wav.0, None).is_err());
    assert!(
        again
            .export(&[], &project.0, Some(History::default()))
            .is_err()
    );
    Ok(())
}

#[test]
fn old_projects_open_and_invalid_history_is_rejected() -> Result<()> {
    let scratch = Scratch::path("sdeck");
    let mut manifest = serde_json::json!({
        "clips":[{"id":1,"a":0,"b":1}],
        "takes":[{"id":1,"name":"Original","frames":1}]
    });
    let write = |data: &serde_json::Value| -> Result<()> {
        let json = serde_json::to_vec(data)?;
        let mut f = File::create(&scratch.0)?;
        f.write_all(PROJECT)?;
        f.write_all(&(json.len() as u32).to_le_bytes())?;
        f.write_all(&json)?;
        f.write_all(&[0; 4])?;
        Ok(())
    };
    write(&manifest)?;
    let (_, current, history) = Session::open(&scratch.0)?;
    assert_eq!(current, [Clip { id: 1, a: 0, b: 1 }]);
    assert_eq!(history, History::default());
    let mut invalid = History::default();
    invalid.undo.push(Snapshot {
        clips: vec![Clip { id: 2, a: 0, b: 1 }],
        view: View::default(),
    });
    manifest["history"] = serde_json::to_value(&invalid)?;
    write(&manifest)?;
    assert!(Session::open(&scratch.0).is_err());
    invalid.undo[0].clips = current;
    invalid.undo[0].view.cursor = 2;
    manifest["history"] = serde_json::to_value(&invalid)?;
    write(&manifest)?;
    assert!(Session::open(&scratch.0).is_err());
    Ok(())
}
