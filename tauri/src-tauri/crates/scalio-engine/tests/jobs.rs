//! Whole jobs against the stand-in engine, and against the real one when it is there.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Rgb, RgbImage, Rgba, RgbaImage};
use scalio_engine::*;

struct Kit {
    dir: tempfile::TempDir,
    engine: EngineFiles,
}

impl Kit {
    fn new(behaviour: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("engine");
        fs::create_dir_all(folder.join("models")).unwrap();
        let engine = EngineFiles::in_folder(&folder);
        fs::copy(env!("CARGO_BIN_EXE_fake-engine"), &engine.program).unwrap();
        for model in Model::ALL {
            for extension in ["bin", "param"] {
                fs::write(engine.models.join(format!("{}.{extension}", model.file_stem())), "x").unwrap();
            }
        }
        fs::write(folder.join("behaviour.txt"), behaviour).unwrap();
        Self { dir, engine }
    }

    /// A name with spaces and letters outside ASCII, as in real folders.
    fn image(&self, name: &str, width: u32, height: u32) -> PathBuf {
        let folder = self.dir.path().join("Fotoğraflar 2026");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        RgbImage::from_fn(width, height, |x, y| Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, 90])).save(&path).unwrap();
        path
    }

    fn work(&self) -> PathBuf {
        self.dir.path().join("work")
    }

    fn run(&self, source: &Path, spec: JobSpec) -> Result<Finished> {
        upscale(&self.engine, source, &spec, &self.work(), &Cancel::default(), &())
    }

    fn calls(&self) -> Vec<String> {
        let text = fs::read_to_string(self.dir.path().join("engine/calls.txt")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }
}

fn spec(size: Size, format: Format) -> JobSpec {
    JobSpec { model: Model::Photo, size, format, quality: 90 }
}

fn scale(factor: u32) -> JobSpec {
    spec(Size::Scale { factor }, Format::Png)
}

fn dimensions(path: &Path) -> (u32, u32) {
    image::image_dimensions(path).unwrap()
}

#[test]
fn every_scale_is_exact_and_the_engine_always_runs_at_four() {
    let kit = Kit::new("");
    let source = kit.image("my photo ş.png", 100, 80);
    let before = fs::read(&source).unwrap();
    for (factor, size) in [(2, (200, 160)), (3, (300, 240)), (4, (400, 320))] {
        let done = kit.run(&source, scale(factor)).unwrap();
        assert_eq!((dimensions(&done.path), (done.width, done.height)), (size, size));
        assert_eq!(done.path.file_name().unwrap().to_str().unwrap(), format!("my photo ş-{}.png", factor - 1));
        assert_eq!(done.path.parent(), source.parent());
    }
    assert_eq!(kit.calls(), vec!["realesrgan-x4plus s=4 t="; 3]);
    assert_eq!(fs::read(&source).unwrap(), before);
    assert!(!kit.work().exists());
}

#[test]
fn an_image_of_a_few_pixels_does_not_hang_the_engine() {
    let kit = Kit::new("");
    let source = kit.image("icon.png", 7, 40);
    let done = kit.run(&source, scale(4)).unwrap();
    assert_eq!(dimensions(&done.path), (28, 160));
    let (before, after) = (image::open(&source).unwrap().to_rgb8(), image::open(&done.path).unwrap().to_rgb8());
    assert_eq!(after.get_pixel(26, 158), before.get_pixel(6, 39));
}

#[test]
fn a_target_width_a_preset_and_every_format_give_exact_pixels() {
    let kit = Kit::new("");
    let source = kit.image("p.png", 100, 80);
    let done = kit.run(&source, spec(Size::Width { pixels: 150 }, Format::Jpeg)).unwrap();
    assert_eq!((dimensions(&done.path), done.path.extension().unwrap().to_str()), ((150, 120), Some("jpg")));
    let preset = Size::Preset { preset: Preset::Card };
    let done = kit.run(&source, JobSpec { model: Model::Drawing, ..spec(preset, Format::Webp) }).unwrap();
    assert_eq!((dimensions(&done.path), done.path.extension().unwrap().to_str()), ((1200, 800), Some("webp")));
    assert_eq!(image::guess_format(&fs::read(&done.path).unwrap()).unwrap(), image::ImageFormat::WebP);
    assert_eq!(kit.calls()[1], "realesrgan-x4plus-anime s=4 t=");
}

#[test]
fn all_input_formats_are_read() {
    let kit = Kit::new("");
    for name in ["a.jpg", "b.jpeg", "c.png", "d.webp", "e.bmp", "f.tif", "g.TIFF"] {
        let source = kit.image(name, 20, 10);
        assert_eq!(dimensions(&kit.run(&source, scale(2)).unwrap().path), (40, 20), "{name}");
    }
}

#[test]
fn transparency_survives_and_becomes_white_in_a_jpeg() {
    let kit = Kit::new("");
    let source = kit.dir.path().join("logo.png");
    RgbaImage::from_pixel(10, 10, Rgba([200, 0, 0, 0])).save(&source).unwrap();
    let png = image::open(kit.run(&source, scale(2)).unwrap().path).unwrap();
    assert!(matches!(&png, DynamicImage::ImageRgba8(i) if i.get_pixel(5, 5)[3] == 0));
    let jpeg = image::open(kit.run(&source, spec(Size::Scale { factor: 2 }, Format::Jpeg)).unwrap().path).unwrap().to_rgb8();
    assert!(jpeg.get_pixel(5, 5).0.iter().all(|c| *c > 250));
}

#[test]
fn a_rotated_phone_photo_comes_out_upright_and_keeps_its_colour_profile() {
    let kit = Kit::new("");
    let source = kit.dir.path().join("phone.jpg");
    let mut icc = vec![0; 128];
    icc[16..20].copy_from_slice(b"RGB ");
    // "Exif", little-endian TIFF, one entry: orientation 6 (turn right).
    let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(fs::File::create(&source).unwrap(), 95);
    encoder.set_icc_profile(icc.clone()).unwrap();
    encoder.set_exif_metadata(exif).unwrap();
    RgbImage::from_pixel(40, 20, Rgb([9, 9, 9])).write_with_encoder(encoder).unwrap();

    let info = &collect(&[source.clone()]).images[0];
    assert_eq!((info.width, info.height), (20, 40));
    let done = kit.run(&source, scale(2)).unwrap();
    assert_eq!(dimensions(&done.path), (40, 80));
    let mut decoder = ImageReader::open(&done.path).unwrap().into_decoder().unwrap();
    assert_eq!(decoder.icc_profile().unwrap(), Some(icc));
}

#[test]
fn running_out_of_graphics_memory_is_retried_once_with_tiles() {
    let kit = Kit::new("memory-once");
    kit.run(&kit.image("p.png", 10, 10), scale(4)).unwrap();
    assert_eq!(kit.calls(), ["realesrgan-x4plus s=4 t=", "realesrgan-x4plus s=4 t=400"]);
    let kit = Kit::new("memory");
    assert_eq!(kit.run(&kit.image("p.png", 10, 10), scale(4)), Err(Error::OutOfMemory));
    assert_eq!(kit.calls().len(), 2);
}

#[test]
fn faults_are_told_apart_and_leave_nothing_behind() {
    for (behaviour, error) in [("no-gpu", Error::NoGpu), ("crash", Error::EngineFailed), ("wrong-size", Error::EngineFailed)] {
        let kit = Kit::new(behaviour);
        let source = kit.image("p.png", 10, 10);
        assert_eq!(kit.run(&source, scale(2)), Err(error), "{behaviour}");
        assert_eq!(fs::read_dir(source.parent().unwrap()).unwrap().count(), 1);
        assert!(!kit.work().exists());
    }
    let kit = Kit::new("bad-exit");
    assert!(kit.run(&kit.image("p.png", 10, 10), scale(2)).is_ok());
    assert_eq!(kit.run(Path::new("Z:/gone.png"), scale(2)), Err(Error::SourceMissing));
    let text = kit.dir.path().join("text.png");
    fs::write(&text, "not an image").unwrap();
    assert_eq!(kit.run(&text, scale(2)), Err(Error::SourceUnreadable));
    let wide = kit.image("wide.png", 4097, 1);
    assert_eq!(kit.run(&wide, spec(Size::Scale { factor: 4 }, Format::Webp)), Err(Error::TooLargeForFormat));
}

#[test]
fn the_probe_answers_whether_the_engine_works() {
    let kit = Kit::new("");
    assert_eq!(probe(&kit.engine, kit.dir.path(), &()), Ok(()));
    assert!(!kit.dir.path().join("probe").exists());
    let kit = Kit::new("no-gpu");
    assert_eq!(probe(&kit.engine, kit.dir.path(), &()), Err(Error::NoGpu));
}

#[test]
fn a_dropped_folder_stands_for_the_images_directly_inside_it() {
    let kit = Kit::new("");
    let b = kit.image("B.png", 10, 10);
    let a = kit.image("a.jpg", 10, 10);
    let folder = b.parent().unwrap().to_owned();
    fs::write(folder.join("notes.txt"), "x").unwrap();
    fs::create_dir(folder.join("folder.png")).unwrap();
    fs::copy(&b, folder.join("folder.png/inner.png")).unwrap();
    let empty = kit.dir.path().join("empty");
    fs::create_dir(&empty).unwrap();

    let found = collect(&[folder.clone(), b.clone(), folder.join("notes.txt"), empty, folder.join("gone.png")]);
    assert_eq!(found.images.iter().map(|i| i.path.clone()).collect::<Vec<_>>(), [a, b]);
    assert_eq!((found.skipped, found.empty_folders), (2, 1));
    assert_eq!((found.images[0].width, found.images[0].height), (10, 10));
}

#[test]
fn thumbnails_and_the_comparison_fit_the_screen() {
    let kit = Kit::new("");
    let source = kit.image("p.png", 500, 1000);
    let small = image::load_from_memory(&thumbnail(&source, 480).unwrap()).unwrap();
    assert_eq!((small.width(), small.height()), (240, 480));
    assert!(thumbnail(&kit.engine.program, 480).is_err());

    let card = spec(Size::Preset { preset: Preset::Card }, Format::Png);
    for (spec, view, size) in [
        (scale(4), View::Fit, (800, 1600)),
        (scale(4), View::Detail, (1200, 800)),
        (card, View::Fit, (1200, 800)),
    ] {
        let done = kit.run(&source, spec).unwrap();
        let shown = compare(&source, &done.path, &spec, view).unwrap();
        assert_eq!((shown.width, shown.height), size);
        for side in [&shown.before, &shown.after] {
            let image = image::load_from_memory(side).unwrap();
            assert_eq!((image.width(), image.height()), size);
        }
        // Both sides show the same place.
        let (before, after) = (image::load_from_memory(&shown.before).unwrap().to_rgb8(), image::load_from_memory(&shown.after).unwrap().to_rgb8());
        let far = before.pixels().zip(after.pixels()).filter(|(a, b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 60)).count();
        assert!(far < (size.0 * size.1 / 20) as usize, "{spec:?} {view:?}: {far} pixels differ");
    }
}

fn queue(kit: &Kit) -> (Queue, Arc<Mutex<Vec<(u64, JobStatus)>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let queue = Queue::new(kit.engine.clone(), &kit.work(), move |job| log.lock().unwrap().push((job.id, job.status)), |_| {});
    (queue, seen)
}

fn wait(queue: &Queue, until: impl Fn(&[Job]) -> bool) -> Vec<Job> {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let jobs = queue.jobs();
        if until(&jobs) {
            return jobs;
        }
        assert!(Instant::now() < end, "{jobs:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_batch_runs_in_order_and_one_bad_file_does_not_stop_it() {
    let kit = Kit::new("");
    let bad = kit.dir.path().join("bad.png");
    fs::write(&bad, "x").unwrap();
    let (queue, seen) = queue(&kit);
    queue.add(vec![kit.image("a.png", 10, 10), bad, kit.image("b.png", 10, 10)], scale(2)).unwrap();
    let jobs = wait(&queue, |jobs| jobs.iter().all(|j| j.status.is_over()));
    assert_eq!(jobs.iter().map(|j| j.status).collect::<Vec<_>>(), [JobStatus::Completed, JobStatus::Failed, JobStatus::Completed]);
    assert_eq!(jobs[1].error, Some(Error::SourceUnreadable));
    assert!(jobs[2].result.as_ref().unwrap().ends_with("b-1.png"));
    let mut order: Vec<u64> = seen.lock().unwrap().iter().map(|s| s.0).collect();
    order.dedup();
    assert_eq!(order, [1, 2, 3]);
    queue.clear_finished();
    assert!(queue.jobs().is_empty());
    assert!(queue.add(vec![], scale(9)).is_err());
}

#[test]
fn cancelling_stops_the_running_engine_and_the_waiting_jobs() {
    let kit = Kit::new("hang");
    let (queue, _) = queue(&kit);
    let source = kit.image("a.png", 10, 10);
    queue.add(vec![source.clone(), source.clone(), source.clone()], scale(2)).unwrap();
    wait(&queue, |_| !kit.calls().is_empty());
    queue.cancel(Some(2));
    assert_eq!(queue.job(2).unwrap().status, JobStatus::Cancelled);
    let start = Instant::now();
    assert!(queue.close(Duration::from_secs(10)));
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(queue.jobs().iter().all(|j| j.status == JobStatus::Cancelled));
    assert_eq!(kit.calls().len(), 1);
    assert!(queue.add(vec![source.clone()], scale(2)).is_err());
    assert_eq!(fs::read_dir(source.parent().unwrap()).unwrap().count(), 1);
}

/// `SCALIO_ENGINE_PATH=… SCALIO_TEST_IMAGE=… cargo test --release -p scalio-engine --test jobs -- --ignored --nocapture`
#[test]
#[ignore = "needs the real engine, a graphics card and a photo"]
fn the_real_engine_enlarges_a_photo() {
    struct Print;
    impl Reporter for Print {
        fn log(&self, line: &str) {
            println!("{line}");
        }
    }
    let engine = EngineFiles::from_system();
    let dir = tempfile::tempdir().unwrap();
    probe(&engine, dir.path(), &Print).unwrap();
    let photo = PathBuf::from(std::env::var_os("SCALIO_TEST_IMAGE").unwrap());
    let source = dir.path().join(photo.file_name().unwrap());
    fs::copy(&photo, &source).unwrap();
    let info = collect(&[source.clone()]).images.remove(0);
    let out = std::env::var_os("SCALIO_TEST_OUT").map(PathBuf::from);
    for factor in (2..=4).filter(|f| std::env::var("SCALIO_TEST_SCALE").map_or(*f != 3, |only| only == f.to_string())) {
        let start = Instant::now();
        let done = upscale(&engine, &source, &scale(factor), &dir.path().join("w"), &Cancel::default(), &Print).unwrap();
        assert_eq!(dimensions(&done.path), (info.width * factor, info.height * factor));
        println!("x{factor}: {}×{} → {:?} in {:.1?}", info.width, info.height, dimensions(&done.path), start.elapsed());
        if let Some(out) = &out {
            fs::copy(&done.path, out.join(format!("x{factor}.png"))).unwrap();
        }
    }
    assert_eq!(fs::read(&source).unwrap(), fs::read(&photo).unwrap());
}
