use super::*;
use crate::{
    record::{rescue, Largest, Quality, SOFTWARE},
    webcam,
};
use gstreamer::{self as gst, prelude::*};
use std::{
    sync::{mpsc, Arc, OnceLock},
    time::{Duration, Instant},
};

const RED: [u8; 3] = [63, 102, 240]; // BT.709 limited range
const GREY: [u8; 3] = [126, 128, 128];
const BLACK: [u8; 3] = [16, 128, 128];
static START: OnceLock<Instant> = OnceLock::new();

/// A camera picture as NV12: left half `a`, right half `b`, each as (Y, U, V).
fn paint(w: usize, h: usize, a: [u8; 3], b: [u8; 3]) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 3 / 2];
    for y in 0..h {
        px[y * w..][..w / 2].fill(a[0]);
        px[y * w + w / 2..][..w / 2].fill(b[0]);
    }
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            let c = if x < w / 4 { a } else { b };
            let i = w * h + y * w + x * 2;
            px[i] = c[1];
            px[i + 1] = c[2];
        }
    }
    px
}
fn show(e: &Engine, px: &[u8], w: usize, h: usize) {
    let (y, uv) = px.split_at(w * h);
    e.frame(
        &Frame {
            planes: [(y, w as u32), (uv, w as u32)],
            width: w as u32,
            height: h as u32,
            color: Color { bt601: false, full_range: false },
        },
        0,
        START.get_or_init(Instant::now).elapsed().as_nanos() as i64 / 100,
    )
    .unwrap()
}
fn rgb(e: &Engine, fx: f32, fy: f32) -> [i32; 3] {
    let (w, h, p) = e.snapshot().unwrap().unwrap();
    let i = (((fy * h as f32) as u32 * w + (fx * w as f32) as u32) * 4) as usize;
    [p[i + 2] as i32, p[i + 1] as i32, p[i] as i32]
}
fn near(a: [i32; 3], b: [i32; 3]) {
    assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 3), "{a:?} is not {b:?}")
}
fn close(a: [u8; 3], b: [u8; 3]) {
    assert!(a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 4), "{a:?} is not {b:?}")
}
/// (Y, U, V) at a point of an NV12 picture.
fn yuv(d: &[u8], (w, h): (usize, usize), x: f32, y: f32) -> [u8; 3] {
    let (x, y) = ((x * w as f32) as usize, (y * h as f32) as usize);
    let c = w * h + y / 2 * w + x / 2 * 2;
    [d[y * w + x], d[c], d[c + 1]]
}

#[test]
fn colors_geometry_and_adjustments_reach_the_output() {
    let e = Engine::new(None).unwrap();
    assert!(e.snapshot().unwrap().is_none() && e.thumb().unwrap().is_none());
    show(&e, &paint(64, 32, RED, GREY), 64, 32);
    near(rgb(&e, 0.2, 0.5), [255, 0, 0]);
    near(rgb(&e, 0.8, 0.5), [128, 128, 128]);
    e.set_look(Look { mirror: true, ..Default::default() }).unwrap();
    near(rgb(&e, 0.8, 0.5), [255, 0, 0]);
    e.set_look(Look { turns: 1, ..Default::default() }).unwrap();
    assert_eq!(e.size(), Some((32, 64)));
    near(rgb(&e, 0.5, 0.2), [255, 0, 0]);
    e.set_look(Look { saturation: -50.0, ..Default::default() }).unwrap();
    let g = rgb(&e, 0.2, 0.5);
    assert!(g[0] == g[1] && g[1] == g[2], "no color left: {g:?}");
    e.set_look(Look { brightness: 50.0, ..Default::default() }).unwrap();
    near(rgb(&e, 0.8, 0.5), [192, 192, 192]);
    e.set_look(Look { temperature: 50.0, ..Default::default() }).unwrap();
    let w = rgb(&e, 0.8, 0.5);
    assert!(w[0] > 145 && w[2] < 110, "warmer: {w:?}");
    e.set_look(Look { aspect: Some(1.0), x: 1.0, ..Default::default() }).unwrap();
    assert_eq!(e.size(), Some((32, 32)));
    near(rgb(&e, 0.1, 0.5), [128, 128, 128]);
    let t = e.thumb().unwrap().unwrap();
    assert_eq!((t.width, t.height), (240, 120), "the thumbnail ignores the crop");
    assert!(t.rgba[(60 * 240 + 20) * 4] > 250 && t.rgba[(60 * 240 + 20) * 4 + 2] < 5, "red comes first");
    e.clear();
    assert!(e.snapshot().unwrap().is_none());
}

#[test]
fn the_window_gets_the_picture_in_the_size_it_shows() {
    let (tx, rx) = mpsc::channel();
    let e = Engine::new(Some(Box::new(move |p| {
        let _ = tx.send(p);
    })))
    .unwrap();
    let place = |w, h| Place { x: 5.0, y: 6.0, w, h, radius: 4.0, stage: [0.0, 0.0, w + 9.0, h + 9.0], glide: false };
    e.place(place(32.0, 16.0)).unwrap();
    show(&e, &paint(64, 32, RED, GREY), 64, 32);
    assert!(
        matches!(rx.try_recv(), Ok(Preview::Place(p)) if p.w == 32.0) && rx.try_recv().is_err(),
        "nothing to see before it is shown"
    );
    e.show(true).unwrap();
    let Ok(Preview::Glow { bgra: glow, .. }) = rx.try_recv() else { panic!("no backdrop") };
    assert_eq!(glow.len(), (GLOW.0 * GLOW.1 * 4) as usize);
    // Red on the left, and dark enough for text everywhere.
    assert!(glow[2] > glow[0] && glow[2] > 40 && glow.chunks(4).all(|p| p[1] < 60), "{:?}", &glow[..4]);
    let Ok(Preview::Picture { width: 32, height: 16, bgra }) = rx.try_recv() else { panic!("no picture") };
    assert_eq!((bgra.len(), bgra[0], bgra[2]), (32 * 16 * 4, 0, 255));
    assert!(matches!(rx.try_recv(), Ok(Preview::Show(true))));
    // The window enlarges by itself, so nothing bigger than the picture is copied.
    e.place(place(640.0, 320.0)).unwrap();
    assert!(rx.try_iter().any(|p| matches!(p, Preview::Picture { width: 64, height: 32, .. })));
    e.clear();
    assert!(rx.try_iter().any(|p| matches!(p, Preview::Show(false))));
}

#[test]
fn video_planes_are_centered_on_black() {
    let e = Engine::new(None).unwrap();
    show(&e, &paint(640, 320, RED, GREY), 640, 320);
    let i = e.0.lock().unwrap();
    let to = planes(&i.gpu, (W as u32, H as u32));
    split(&i.gpu, i.canvas.as_ref().unwrap(), &to);
    let mut d = vec![0; LEN];
    let t = Instant::now();
    i.gpu.read(&[&to[0], &to[1]], &mut d).unwrap();
    println!("reading 1080p took {:.1} ms", t.elapsed().as_secs_f32() * 1e3);
    // 2:1 picture, so there is black above and below.
    for (x, y, c) in [(0.2, 0.5, RED), (0.8, 0.5, GREY), (0.5, 0.02, BLACK), (0.5, 0.98, BLACK)] {
        close(yuv(&d, (W, H), x, y), c);
    }
}

/// Encodes pictures the way a phone does and gives one access unit per picture.
fn encoded(n: usize, (w, h): (usize, usize), px: &[u8]) -> Vec<Vec<u8>> {
    let p = gst::parse::launch(&format!("appsrc name=in format=time caps=video/x-raw,format=NV12,width={w},height={h},framerate=30/1,colorimetry=bt709 ! videoconvert ! x264enc tune=zerolatency key-int-max=1000 ! video/x-h264,profile=baseline,stream-format=byte-stream,alignment=au ! appsink name=out sync=false")).unwrap().downcast::<gst::Pipeline>().unwrap();
    let (src, sink) = (
        p.by_name("in").unwrap().downcast::<gstreamer_app::AppSrc>().unwrap(),
        p.by_name("out").unwrap().downcast::<gstreamer_app::AppSink>().unwrap(),
    );
    p.set_state(gst::State::Playing).unwrap();
    for i in 0..n {
        let mut b = gst::Buffer::from_slice(px.to_vec());
        b.get_mut().unwrap().set_pts(gst::ClockTime::from_mseconds(i as u64 * 33));
        src.push_buffer(b).unwrap();
    }
    src.end_of_stream().unwrap();
    let v = std::iter::from_fn(|| sink.pull_sample().ok())
        .map(|s| s.buffer().unwrap().map_readable().unwrap().to_vec())
        .collect();
    p.set_state(gst::State::Null).unwrap();
    v
}

#[test]
fn every_picture_is_decoded_at_once_and_damage_passes() {
    crate::init().unwrap();
    let units = encoded(40, (640, 360), &paint(640, 360, RED, GREY));
    assert_eq!(units.len(), 40);
    let mut d = Decoder::new().unwrap();
    let mut worst = Duration::ZERO;
    for (i, u) in units.iter().enumerate() {
        let (t, mut n) = (Instant::now(), 0);
        d.feed(u, |f| {
            n += 1;
            assert_eq!((f.width, f.height, f.color), (640, 360, Color { bt601: false, full_range: false }));
            let at = |x: usize| {
                [
                    f.planes[0].0[100 * f.planes[0].1 as usize + x],
                    f.planes[1].0[50 * f.planes[1].1 as usize + x / 2 * 2],
                    f.planes[1].0[50 * f.planes[1].1 as usize + x / 2 * 2 + 1],
                ]
            };
            close(at(100), RED);
            close(at(500), GREY);
            Ok(())
        })
        .unwrap();
        assert_eq!(n, 1, "picture {i} came late");
        if i > 0 {
            worst = worst.max(t.elapsed());
        }
    }
    println!("slowest picture took {:.1} ms", worst.as_secs_f32() * 1e3);
    // Garbage and a missing piece must not end it. The next keyframe repairs the picture.
    let _ = d.feed(&[0, 0, 0, 1, 0x41, 1, 2, 3, 4, 5, 6, 7], |_| Ok(()));
    let _ = d.feed(&units[5][..units[5].len() / 2], |_| Ok(()));
    let mut n = 0;
    for u in units.iter().take(20) {
        let _ = d.feed(u, |_| {
            n += 1;
            Ok(())
        });
    }
    assert!(n >= 18, "{n} pictures after the damage");
}

/// Every picture in a finished file: its time in milliseconds and (Y, U, V) at the given points.
fn play(path: &Path, at: &[(f32, f32)]) -> ((usize, usize), Vec<(u64, Vec<[u8; 3]>)>) {
    let p = gst::parse::launch("filesrc name=in ! qtdemux ! h264parse ! avdec_h264 ! videoconvert ! video/x-raw,format=NV12 ! appsink name=out sync=false").unwrap().downcast::<gst::Pipeline>().unwrap();
    p.by_name("in").unwrap().set_property("location", path);
    let sink = p.by_name("out").unwrap().downcast::<gstreamer_app::AppSink>().unwrap();
    p.set_state(gst::State::Playing).unwrap();
    let (mut size, mut all) = ((0, 0), vec![]);
    while let Ok(s) = sink.pull_sample() {
        let i = gstreamer_video::VideoInfo::from_caps(s.caps().unwrap()).unwrap();
        size = (i.width() as usize, i.height() as usize);
        let (b, stride) = (s.buffer().unwrap(), i.stride()[0] as usize);
        let (d, c) = (b.map_readable().unwrap(), i.offset()[1]);
        all.push((
            b.pts().unwrap().mseconds(),
            at.iter()
                .map(|(x, y)| {
                    let (x, y) = ((x * size.0 as f32) as usize, (y * size.1 as f32) as usize);
                    let c = c + y / 2 * stride + x / 2 * 2;
                    [d[y * stride + x], d[c], d[c + 1]]
                })
                .collect(),
        ));
    }
    p.set_state(gst::State::Null).unwrap();
    (size, all)
}
fn folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("iris-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn done(rx: &mpsc::Receiver<RecordEvent>) -> (Vec<u64>, Result<std::path::PathBuf>) {
    let mut secs = vec![];
    loop {
        match rx.recv_timeout(Duration::from_secs(30)).unwrap() {
            RecordEvent::Seconds(s) => secs.push(s),
            RecordEvent::Done(r) => break (secs, r),
        }
    }
}

#[test]
fn a_recording_holds_the_finished_picture_and_survives_a_crash() {
    crate::init().unwrap();
    let dir = folder("rec");
    let (e, file, (tx, rx)) = (Engine::new(None).unwrap(), dir.join("Iris a.mp4"), mpsc::channel());
    assert!(e.start_recording(&file, Plan::new(30), |_| {}).is_err(), "nothing to record yet");
    let px = paint(640, 360, RED, GREY);
    let run = |n: usize| {
        for _ in 0..n {
            show(&e, &px, 640, 360);
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    run(1);
    e.start_recording(&file, Plan::new(30), move |x| {
        let _ = tx.send(x);
    })
    .unwrap();
    let start = Instant::now();
    run(150);
    // What the disk holds at this moment is all a crash would leave.
    std::fs::copy(dir.join("Iris a.recording.mp4"), dir.join("Iris b.recording.mp4")).unwrap();
    // Adjustments made while recording are in the file, and a new shape keeps the file's size.
    e.set_look(Look { mirror: true, ..Default::default() }).unwrap();
    run(20);
    e.set_look(Look { aspect: Some(1.0), ..Default::default() }).unwrap();
    run(20);
    // The pictures carry the real time, and a busy machine needs longer for all of them.
    let took = start.elapsed().as_secs();
    e.stop_recording();
    let (secs, r) = done(&rx);
    assert_eq!((&r.unwrap(), dir.join("Iris a.recording.mp4").exists()), (&file, false));
    assert!(
        secs.windows(2).all(|w| w[1] == w[0] + 1) && (5.max(took - 1)..=took + 1).contains(&(secs.len() as u64)),
        "{secs:?} in {took} s"
    );
    let (size, all) = play(&file, &[(0.3, 0.5), (0.7, 0.5), (0.05, 0.5)]);
    assert_eq!(size, (640, 360));
    println!(
        "{} pictures, last at {} ms, {} bytes",
        all.len(),
        all.last().unwrap().0,
        std::fs::metadata(&file).unwrap().len()
    );
    assert!(all.len() >= 180 && all.windows(2).all(|w| w[1].0 > w[0].0), "{} pictures", all.len());
    close(all[60].1[0], RED);
    close(all[60].1[1], GREY);
    close(all[162].1[0], GREY);
    close(all[162].1[1], RED);
    close(all.last().unwrap().1[2], BLACK);
    // The crashed copy is completed at the next start, also when it breaks off inside a piece. Foreign files are left alone.
    let half = std::fs::read(dir.join("Iris b.recording.mp4")).unwrap();
    std::fs::write(dir.join("Iris d.recording.mp4"), &half[..half.len() * 9 / 10]).unwrap();
    std::fs::write(dir.join("other.recording.mp4"), b"mine").unwrap();
    std::fs::write(dir.join("Iris c.recording.mp4"), b"not a video").unwrap();
    let mut saved = rescue(&dir, "Iris ");
    saved.sort();
    assert_eq!(saved, [dir.join("Iris b.mp4"), dir.join("Iris d.mp4")]);
    assert!(dir.join("other.recording.mp4").exists() && dir.join("Iris c.recording.mp4").exists());
    for f in saved {
        let (_, all) = play(&f, &[(0.3, 0.5)]);
        println!("rescued {} pictures", all.len());
        assert!(all.len() >= 60, "{} pictures rescued", all.len());
        close(all[30].1[0], RED);
    }
    // Snapshots are plain PNG files.
    let (w, h, px) = e.snapshot().unwrap().unwrap();
    crate::record::save_png(&dir.join("s.png"), w, h, &px).unwrap();
    assert!(std::fs::read(dir.join("s.png")).unwrap().starts_with(b"\x89PNG"));
    crate::record::save_jpeg(&dir.join("s.jpg"), w, h, &px).unwrap();
    let jpeg = gst::parse::launch(
        "filesrc name=in ! jpegdec ! videoconvert ! video/x-raw,format=BGRx ! appsink name=out sync=false",
    )
    .unwrap()
    .downcast::<gst::Pipeline>()
    .unwrap();
    jpeg.by_name("in").unwrap().set_property("location", dir.join("s.jpg"));
    let out = jpeg.by_name("out").unwrap().downcast::<gstreamer_app::AppSink>().unwrap();
    jpeg.set_state(gst::State::Playing).unwrap();
    let back = out.pull_sample().unwrap().buffer().unwrap().map_readable().unwrap().to_vec();
    jpeg.set_state(gst::State::Null).unwrap();
    assert_eq!(back.len(), px.len());
    for x in [w / 4, w * 3 / 4] {
        let at = ((h / 2 * w + x) * 4) as usize;
        let (a, b) = (&back[at..at + 3], &px[at..at + 3]);
        assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 4), "{a:?} is not {b:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_recording_can_be_smaller_than_the_picture() {
    crate::init().unwrap();
    let dir = folder("small");
    let (e, file, (tx, rx)) = (Engine::new(None).unwrap(), dir.join("a.mp4"), mpsc::channel());
    let px = paint(1920, 1080, RED, GREY);
    show(&e, &px, 1920, 1080);
    let plan = Plan { fps: 30, quality: Quality::High, largest: Largest::P720 };
    e.start_recording(&file, plan, move |x| {
        let _ = tx.send(x);
    })
    .unwrap();
    for _ in 0..8 {
        show(&e, &px, 1920, 1080);
        std::thread::sleep(Duration::from_millis(50));
    }
    e.stop_recording();
    done(&rx).1.unwrap();
    assert_eq!(e.size(), Some((1920, 1080)), "the live picture keeps its size");
    let (size, all) = play(&file, &[(0.02, 0.02), (0.98, 0.98)]);
    assert_eq!(size, (1280, 720));
    let last = &all.last().unwrap().1;
    close(last[0], RED);
    close(last[1], GREY);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn records_without_a_hardware_encoder_and_says_when_nothing_came() {
    crate::init().unwrap();
    let dir = folder("soft");
    let (e, file, (tx, rx)) = (Engine::new(None).unwrap(), dir.join("a.mp4"), mpsc::channel());
    let px = paint(640, 360, RED, GREY);
    show(&e, &px, 640, 360);
    SOFTWARE.set(true);
    let start = || {
        let tx = tx.clone();
        e.start_recording(&file, Plan::new(30), move |x| {
            let _ = tx.send(x);
        })
        .unwrap()
    };
    start();
    e.stop_recording();
    assert!(
        done(&rx).1.is_err() && std::fs::read_dir(&dir).unwrap().next().is_none(),
        "nothing is left of an empty recording"
    );
    start();
    for _ in 0..40 {
        show(&e, &px, 640, 360);
        std::thread::sleep(Duration::from_millis(30));
    }
    e.stop_recording();
    done(&rx).1.unwrap();
    let (_, all) = play(&file, &[(0.3, 0.5)]);
    std::fs::remove_dir_all(dir).unwrap();
    assert!(all.len() >= 36, "{}", all.len());
    close(all[20].1[0], RED);
}

/// A machine without a graphics card can't record 4K at full speed, so this checks that the file is right, not how many pictures made it.
#[test]
fn recording_4k_leaves_pictures_out_instead_of_stopping() {
    crate::init().unwrap();
    let dir = folder("4k");
    let (e, file, (tx, rx)) = (Arc::new(Engine::new(None).unwrap()), dir.join("a.mp4"), mpsc::channel());
    let t4 = [paint(3840, 2160, RED, GREY), paint(3840, 2160, GREY, RED)];
    show(&e, &t4[0], 3840, 2160);
    e.start_recording(&file, Plan::new(30), move |x| {
        let _ = tx.send(x);
    })
    .unwrap();
    let (t, mut worst) = (Instant::now(), Duration::ZERO);
    for i in 1..=45 {
        let one = Instant::now();
        show(&e, &t4[i % 2], 3840, 2160);
        worst = worst.max(one.elapsed());
        std::thread::sleep(Duration::from_millis(33 * i as u64).saturating_sub(t.elapsed()));
    }
    println!("45 pictures in {} ms, slowest took {:.1} ms", t.elapsed().as_millis(), worst.as_secs_f32() * 1e3);
    e.stop_recording();
    done(&rx).1.unwrap();
    let (size, all) = play(&file, &[]);
    std::fs::remove_dir_all(dir).unwrap();
    println!("{} in the file", all.len());
    assert!(size == (3840, 2160) && all.len() >= 10, "{} of 45", all.len());
}

/// Decodes the feed the way the page does, and looks at the result.
fn watch_the_feed() {
    crate::init().unwrap();
    let (e, page, (tx, rx)) = (Engine::new(None).unwrap(), Engine::new(None).unwrap(), mpsc::channel());
    let px = paint(640, 360, RED, GREY);
    let mut decoder = page.decoder().unwrap();
    let output = |tx: mpsc::Sender<_>| -> Output {
        Arc::new(move |key, time, data: &[u8]| {
            let _ = tx.send((key, time, data.to_vec()));
        })
    };
    e.set_stream(Some(output(tx)));
    let mut times = vec![];
    // Shows `n` pictures and returns which of the ones that came out were full, and how long the slowest took.
    let mut run = |n: usize| {
        let (mut keys, mut slowest) = (vec![], Duration::ZERO);
        for _ in 0..n {
            let t = Instant::now();
            show(&e, &px, 640, 360);
            while let Ok((key, time, data)) = rx.recv_timeout(Duration::from_millis(33).saturating_sub(t.elapsed())) {
                slowest = slowest.max(t.elapsed());
                keys.push(key);
                times.push(time);
                decoder.feed(&data, |f| page.frame(&f, 0, time)).unwrap();
            }
        }
        (keys, slowest)
    };
    // Opening the encoder takes a moment. Pictures until then are left out.
    let mut first = vec![];
    for _ in 0..30 {
        first = run(5).0;
        if !first.is_empty() {
            break;
        }
    }
    assert!(first[0], "starts with a full picture");
    let (keys, slowest) = run(25);
    println!(
        "{} of 25 pictures, slowest took {:.1} ms, {} full",
        keys.len(),
        slowest.as_secs_f32() * 1e3,
        keys.iter().filter(|k| **k).count()
    );
    assert!(keys.len() >= 22, "every picture comes out before the next one goes in: {}", keys.len());
    near(rgb(&page, 0.2, 0.5), [255, 0, 0]);
    near(rgb(&page, 0.8, 0.5), [128, 128, 128]);
    e.refresh_stream();
    assert!(run(40).0.contains(&true), "a new viewer gets a full picture");
    // A new shape gets an encoder of its own, so there are no bars.
    e.set_look(Look { aspect: Some(1.0), mirror: true, ..Default::default() }).unwrap();
    for _ in 0..12 {
        run(10);
        if page.size() == Some((360, 360)) {
            break;
        }
    }
    assert_eq!(page.size(), Some((360, 360)));
    near(rgb(&page, 0.8, 0.5), [255, 0, 0]);
    e.set_stream(None);
    run(3);
    assert!(run(10).0.is_empty(), "nothing is encoded when nobody watches");
    assert!(times.windows(2).all(|w| w[1] > w[0]), "{times:?}");
}
#[test]
fn the_feed_delivers_the_finished_picture() {
    watch_the_feed()
}
#[test]
fn the_feed_works_without_a_hardware_encoder() {
    SOFTWARE.set(true);
    watch_the_feed()
}

/// Changes this system: sets the webcam up, looks at it as another program would, and removes it.
/// Needs v4l2loopback, v4l2-ctl and the administrator's password: cargo test -p iris-media -- --ignored webcam
#[test]
#[ignore = "changes the system"]
fn another_program_sees_the_webcam() {
    let e = Engine::new(None).unwrap();
    assert!(webcam::elevate("--webcam-install", 0).unwrap());
    assert_eq!((webcam::installed(), webcam::ensure("Iris").unwrap().as_str()), (webcam::Installed::Yes, "Iris"));
    let dev = webcam::device().unwrap();
    // The first picture makes it a camera. Then somebody looks, while the app goes on.
    let until = |f: &mut dyn FnMut() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(60), "took too long");
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    let info = || {
        String::from_utf8(
            std::process::Command::new("v4l2-ctl")
                .arg("-d")
                .arg(&dev)
                .arg("--info")
                .output()
                .expect("v4l2-ctl is missing")
                .stdout,
        )
        .unwrap()
    };
    until(&mut || {
        assert!(!e.webcam_beat(), "nobody looks yet");
        let i = info();
        let own = i.split("Device Caps").nth(1).unwrap_or_default();
        own.contains("Video Capture") && !own.contains("Video Output")
    });
    let d = folder("webcam");
    let look = |live: bool| {
        let to = d.join(format!("{live}.yuyv"));
        let mut p = std::process::Command::new("v4l2-ctl")
            .arg("-d")
            .arg(&dev)
            .args(["--stream-mmap", "--stream-skip=6", "--stream-count=1"])
            .arg(format!("--stream-to={}", to.display()))
            .spawn()
            .unwrap();
        let mut noticed = false;
        until(&mut || {
            if live {
                show(&e, &paint(640, 360, RED, GREY), 640, 360);
            }
            noticed |= e.webcam_beat();
            p.try_wait().unwrap().is_some()
        });
        assert!(noticed, "the app knows that somebody looks");
        let px = std::fs::read(to).unwrap();
        assert_eq!(px.len(), 1920 * 1080 * 2);
        move |x: usize, y: usize| {
            let i = (y * 1920 + x / 2 * 2) * 2;
            [px[i], px[i + 1], px[i + 3]]
        }
    };
    assert_eq!(look(false)(10, 10), BLACK, "the placeholder");
    e.set_webcam(true);
    let at = look(true);
    close(at(300, 540), RED);
    close(at(1600, 540), GREY);
    e.set_webcam(false);
    assert_eq!(look(false)(300, 540), BLACK, "never a frozen picture");
    std::fs::remove_dir_all(d).unwrap();
    // The app goes on meanwhile, and lets go of the camera by itself.
    let removing = std::thread::spawn(|| webcam::elevate("--webcam-remove", 0));
    until(&mut || {
        e.webcam_beat();
        removing.is_finished()
    });
    assert!(removing.join().unwrap().unwrap());
    assert_eq!(webcam::installed(), webcam::Installed::No);
}
