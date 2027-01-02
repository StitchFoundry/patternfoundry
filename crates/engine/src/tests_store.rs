//! The stores of PDF presets and ICC profiles (#2168, #2174): what one session saves, the next one
//! finds; damaged or oversized files are skipped, never fatal.

use serde_json::{Value, json};
use vectorcraft_color::cms;

use crate::Session;
use crate::store::{MAX_PRESET_FILE, file_stem};

fn fresh_dir(tag: &str) -> std::path::PathBuf {
    let dir = vectorcraft_testkit::temp_dir(&format!("store-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn saved_names(s: &mut Session) -> Vec<String> {
    let v = s.execute("pdf.preset.list", &json!({})).unwrap();
    v["presets"].as_array().unwrap().iter().filter(|p| p["builtIn"] == false).map(|p| p["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn saved_presets_come_back_in_the_next_session_and_renames_and_deletes_follow() {
    let dir = fresh_dir("presets").join("PDF Presets");
    let mut a = Session::new();
    a.attach_pdf_preset_store(dir.clone());
    a.execute("pdf.preset.save", &json!({"name": "Press", "description": "for the printer", "preset": "Press Quality"})).unwrap();
    a.execute("pdf.preset.save", &json!({"name": "Web"})).unwrap();
    a.execute("pdf.preset.save", &json!({"name": "Web", "newName": "Screen"})).unwrap();
    a.execute("pdf.preset.save", &json!({"name": "Old"})).unwrap();
    a.execute("pdf.preset.delete", &json!({"name": "Old"})).unwrap();

    let mut b = Session::new();
    b.attach_pdf_preset_store(dir.clone());
    assert_eq!(saved_names(&mut b), ["Press", "Screen"]);
    let press = b.prefs.pdf_presets.iter().find(|p| p.name == "Press").unwrap();
    assert_eq!(press.description, "for the printer");
    assert_eq!(press.settings, b.pdf_presets().into_iter().find(|p| p.name == "Press Quality").unwrap().settings);
    // The file of a name that is gone is gone.
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    assert!(!dir.join(format!("{}.vcpdfpresets", file_stem("Old"))).exists());
}

#[test]
fn a_rename_that_cannot_be_written_keeps_the_preset_under_its_old_name() {
    let dir = fresh_dir("rename-fails").join("PDF Presets");
    let mut a = Session::new();
    a.attach_pdf_preset_store(dir.clone());
    a.execute("pdf.preset.save", &json!({"name": "Web", "description": "for screens"})).unwrap();
    // The test puts a folder where the new name's file goes, so the write fails as it would on a full disk.
    std::fs::create_dir(dir.join(format!("{}.vcpdfpresets", file_stem("Screen")))).unwrap();
    a.execute("pdf.preset.save", &json!({"name": "Web", "newName": "Screen"})).unwrap();

    let mut b = Session::new();
    b.attach_pdf_preset_store(dir.clone());
    assert_eq!(saved_names(&mut b), ["Web"]);
    assert_eq!(b.prefs.pdf_presets[0].description, "for screens");
    assert!(dir.join(format!("{}.vcpdfpresets", file_stem("Web"))).is_file());
}

#[test]
fn a_rename_that_only_changes_case_keeps_one_file() {
    let dir = fresh_dir("rename-case").join("PDF Presets");
    let mut a = Session::new();
    a.attach_pdf_preset_store(dir.clone());
    a.execute("pdf.preset.save", &json!({"name": "Web"})).unwrap();
    a.execute("pdf.preset.save", &json!({"name": "Web", "newName": "WEB", "description": "renamed"})).unwrap();

    let mut b = Session::new();
    b.attach_pdf_preset_store(dir.clone());
    assert_eq!(saved_names(&mut b), ["WEB"]);
    assert_eq!(b.prefs.pdf_presets[0].description, "renamed");
    assert_eq!(file_names(&dir), [format!("{}.vcpdfpresets", file_stem("WEB"))]);
}

fn file_names(dir: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
}

/// Windows does not allow replacing a read-only file or writing into it, so the write fails.
#[cfg(windows)]
#[test]
fn a_rename_that_only_changes_case_and_cannot_be_written_keeps_the_old_file() {
    let dir = fresh_dir("rename-case-fails").join("PDF Presets");
    let mut a = Session::new();
    a.attach_pdf_preset_store(dir.clone());
    a.execute("pdf.preset.save", &json!({"name": "Web", "description": "for screens"})).unwrap();
    let old = dir.join(format!("{}.vcpdfpresets", file_stem("Web")));
    let writable = std::fs::metadata(&old).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&old, read_only).unwrap();
    a.execute("pdf.preset.save", &json!({"name": "Web", "newName": "WEB"})).unwrap();
    std::fs::set_permissions(&old, writable).unwrap();

    let mut b = Session::new();
    b.attach_pdf_preset_store(dir.clone());
    assert_eq!(saved_names(&mut b), ["Web"]);
    assert_eq!(b.prefs.pdf_presets[0].description, "for screens");
    assert_eq!(file_names(&dir), [format!("{}.vcpdfpresets", file_stem("Web"))]);
}

/// Where file names keep case apart, a folder named like the new file makes the rename fail.
#[cfg(not(any(windows, target_vendor = "apple")))]
#[test]
fn a_rename_that_only_changes_case_and_cannot_be_moved_keeps_the_old_preset() {
    let dir = fresh_dir("rename-case-blocked").join("PDF Presets");
    let mut a = Session::new();
    a.attach_pdf_preset_store(dir.clone());
    a.execute("pdf.preset.save", &json!({"name": "Web", "description": "for screens"})).unwrap();
    std::fs::create_dir(dir.join(format!("{}.vcpdfpresets", file_stem("WEB")))).unwrap();
    a.execute("pdf.preset.save", &json!({"name": "Web", "newName": "WEB", "description": "renamed"})).unwrap();

    let mut b = Session::new();
    b.attach_pdf_preset_store(dir.clone());
    assert_eq!(saved_names(&mut b), ["Web"]);
    assert_eq!(b.prefs.pdf_presets[0].description, "for screens");
}

#[test]
fn a_folder_that_does_not_exist_yet_takes_the_presets_the_preferences_held() {
    let dir = fresh_dir("seed").join("PDF Presets");
    let mut a = Session::new();
    a.execute("pdf.preset.save", &json!({"name": "From Preferences"})).unwrap();
    a.attach_pdf_preset_store(dir.clone());
    assert!(dir.is_dir(), "written at once");
    let mut b = Session::new();
    b.attach_pdf_preset_store(dir);
    assert_eq!(saved_names(&mut b), ["From Preferences"]);
}

#[test]
fn damaged_unsafe_and_oversized_preset_files_are_skipped() {
    let dir = fresh_dir("damaged").join("PDF Presets");
    let mut a = Session::new();
    a.attach_pdf_preset_store(dir.clone());
    a.execute("pdf.preset.save", &json!({"name": "Good"})).unwrap();
    let write = |name: &str, bytes: &[u8]| std::fs::write(dir.join(name), bytes).unwrap();
    write("a-not-json.vcpdfpresets", b"{ not json");
    write("b-other-format.vcpdfpresets", br#"{"format": "something else", "presets": []}"#);
    let huge = vec![b' '; MAX_PRESET_FILE as usize + 1];
    write("c-huge.vcpdfpresets", &huge);
    write("d-readme.txt", b"ignored");
    let good = std::fs::read_to_string(dir.join(format!("{}.vcpdfpresets", file_stem("Good")))).unwrap();
    // A built-in name, an empty name, a second "good" in another case, and values no export accepts.
    let mut file: Value = serde_json::from_str(&good).unwrap();
    let mut preset = file["presets"][0].clone();
    for name in ["High Quality Print", "  ", "GOOD"] {
        preset["name"] = json!(name);
        file["presets"].as_array_mut().unwrap().push(preset.clone());
    }
    preset["name"] = json!("Bad Values");
    preset["settings"]["advanced"]["fontSubsetPercent"] = json!(500);
    file["presets"].as_array_mut().unwrap().push(preset);
    write("e-mixed.vcpdfpresets", file.to_string().as_bytes());

    let mut b = Session::new();
    b.attach_pdf_preset_store(dir);
    assert_eq!(saved_names(&mut b), ["Good"]);
}

/// An ICC file of an RGB profile named `name` (a built-in one with its description replaced by a
/// name of the same length).
fn icc_named(name: &str) -> Vec<u8> {
    let builtin = cms::DISPLAY_P3;
    assert_eq!(builtin.len(), name.len());
    let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    let mut bytes = cms::icc_bytes(builtin).unwrap().to_vec();
    let (from, to) = (utf16(builtin), utf16(name));
    let at = bytes.windows(from.len()).position(|w| w == from).unwrap();
    bytes[at..at + to.len()].copy_from_slice(&to);
    bytes
}

#[test]
fn stored_profiles_register_again_and_removing_one_removes_its_copy() {
    let dir = fresh_dir("profiles").join("Color Profiles");
    std::fs::create_dir_all(&dir).unwrap();
    let name = "StoreRGB-1";
    let file = format!("{}.icc", file_stem(name));
    std::fs::write(dir.join("junk.icc"), b"not a profile").unwrap();
    std::fs::write(dir.join("empty.icc"), b"").unwrap();
    std::fs::write(dir.join(&file), icc_named(name)).unwrap();
    assert!(cms::profile(name).is_none());

    let mut s = Session::new();
    s.attach_profile_store(dir.clone());
    assert!(cms::profile(name).is_some_and(|p| !p.builtin), "registered from the store");

    // A profile loaded from elsewhere is copied in, whatever the file is called.
    let other = "StoreRGB-2";
    let loose = vectorcraft_testkit::temp_dir("store-loose").join("whatever.icm");
    std::fs::write(&loose, icc_named(other)).unwrap();
    let r = s.execute("color.loadProfile", &json!({"path": loose.to_str().unwrap()})).unwrap();
    assert_eq!((r["name"].as_str(), r["remembered"].as_bool()), (Some(other), Some(true)));
    std::fs::remove_file(&loose).unwrap();
    assert_eq!(std::fs::read(dir.join(format!("{}.icc", file_stem(other)))).unwrap(), icc_named(other));

    let r = s.execute("color.removeProfile", &json!({"name": name})).unwrap();
    assert_eq!(r["removed"], name);
    assert!(cms::profile(name).is_none() && !dir.join(&file).exists());
    assert!(s.execute("color.removeProfile", &json!({"name": name})).is_err(), "already gone");
    assert!(s.execute("color.removeProfile", &json!({"name": cms::SRGB})).is_err(), "built-in profiles stay");
    s.execute("color.removeProfile", &json!({"name": other})).unwrap();
}

#[test]
fn saved_measurement_sets_load_into_any_pattern_and_bad_files_are_skipped() {
    let dir = fresh_dir("measurements").join("Measurements");
    // Made-up measurements, not anyone's.
    let mut a = Session::new();
    a.execute("file.new", &json!({})).unwrap();
    assert!(a.execute("measure.saveSet", &json!({})).is_err(), "no folder attached: nowhere to keep them");
    a.attach_measurement_store(dir.clone());
    assert!(a.execute("measure.saveSet", &json!({})).is_err(), "nothing to save");
    a.execute("measure.set", &json!({"name": "Me", "values": {"bust": 880, "waist": 680}, "formulas": {"half_bust": "bust / 2"}, "share": true}))
        .unwrap();
    let r = a.execute("measure.saveSet", &json!({})).unwrap();
    assert_eq!(r["sets"], json!([{"name": "Me", "count": 3, "size": null}]));
    a.execute("measure.saveSet", &json!({"name": "Sam"})).unwrap();
    // The file holds the set, not shared, and nothing else.
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(files.len(), 2);
    let me = std::fs::read_to_string(dir.join(format!("{}.pfmeasure", file_stem("Me")))).unwrap();
    let v: Value = serde_json::from_str(&me).unwrap();
    assert_eq!(
        (v["format"].as_str(), v["set"]["values"]["bust"].as_f64(), v["set"].get("share")),
        (Some("patternfoundry-measurements"), Some(880.0), None)
    );
    // Another session, another pattern: the set loads, and undoes.
    let mut b = Session::new();
    b.attach_measurement_store(dir.clone());
    b.execute("file.new", &json!({})).unwrap();
    let sets = b.execute("measure.sets", &json!({})).unwrap();
    assert_eq!((sets["store"].as_bool(), sets["sets"].as_array().unwrap().len()), (Some(true), 2));
    let info = b.execute("measure.loadSet", &json!({"name": "me"})).unwrap();
    assert_eq!((info["name"].as_str(), info["computed"]["half_bust"].as_f64(), info["share"].as_bool()), (Some("Me"), Some(440.0), Some(false)));
    b.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(b.execute("measure.info", &json!({})).unwrap()["values"], json!({}));
    assert!(b.execute("measure.loadSet", &json!({"name": "Nobody"})).is_err());
    // A damaged file, and one with a value no set can hold, are passed over.
    std::fs::write(dir.join("broken.pfmeasure"), b"{ not json").unwrap();
    std::fs::write(dir.join("odd.pfmeasure"), br#"{"format":"patternfoundry-measurements","set":{"name":"Odd","values":{"bust":-5}}}"#).unwrap();
    let names: Vec<String> =
        b.execute("measure.sets", &json!({})).unwrap()["sets"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["Me", "Sam"]);
    // Deleted, it is gone.
    let r = b.execute("measure.deleteSet", &json!({"name": "Sam"})).unwrap();
    assert_eq!(r["sets"].as_array().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_set_saved_again_under_another_case_replaces_the_old_one() {
    // Made-up measurements, not anyone's. Set names match without regard to case (`loadSet`,
    // `deleteSet`), so saving "me" over "Me" must replace it, not leave the old file behind.
    let dir = fresh_dir("measurements-case").join("Measurements");
    let mut a = Session::new();
    a.attach_measurement_store(dir.clone());
    a.execute("file.new", &json!({})).unwrap();
    a.execute("measure.set", &json!({"name": "Me", "values": {"bust": 880}})).unwrap();
    a.execute("measure.saveSet", &json!({})).unwrap();
    a.execute("measure.set", &json!({"values": {"bust": 900}})).unwrap();
    let r = a.execute("measure.saveSet", &json!({"name": "me"})).unwrap();
    assert_eq!(r["sets"].as_array().unwrap().len(), 1);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "one file per set");
    let info = a.execute("measure.loadSet", &json!({"name": "ME"})).unwrap();
    assert_eq!((info["name"].as_str(), info["values"]["bust"].as_f64()), (Some("me"), Some(900.0)), "the newer values");
    a.execute("measure.deleteSet", &json!({"name": "Me"})).unwrap();
    assert_eq!(a.execute("measure.sets", &json!({})).unwrap()["sets"], json!([]), "deleted, nothing comes back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_set_saved_again_under_another_case_of_a_non_ascii_name_replaces_the_old_one() {
    // Made-up measurements, not anyone's. File names fold case for every letter, so "JOSÉ" and
    // "José" are one set: saving one over the other must leave one file and the newer values.
    let dir = fresh_dir("measurements-unicode-case").join("Measurements");
    let mut a = Session::new();
    a.attach_measurement_store(dir.clone());
    a.execute("file.new", &json!({})).unwrap();
    a.execute("measure.set", &json!({"name": "José", "values": {"bust": 880}})).unwrap();
    a.execute("measure.saveSet", &json!({})).unwrap();
    a.execute("measure.set", &json!({"values": {"bust": 900}})).unwrap();
    let r = a.execute("measure.saveSet", &json!({"name": "JOSÉ"})).unwrap();
    assert_eq!(r["sets"].as_array().unwrap().len(), 1);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "one file per set");
    let info = a.execute("measure.loadSet", &json!({"name": "josé"})).unwrap();
    assert_eq!((info["name"].as_str(), info["values"]["bust"].as_f64()), (Some("JOSÉ"), Some(900.0)), "the newer values");
    a.execute("measure.deleteSet", &json!({"name": "josé"})).unwrap();
    assert_eq!(a.execute("measure.sets", &json!({})).unwrap()["sets"], json!([]), "deleted, nothing comes back");
    let _ = std::fs::remove_dir_all(&dir);
}
