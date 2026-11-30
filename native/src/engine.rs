use crate::index::DeviceIndex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, SystemTime},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::*,
};

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Slot {
    pub text: String,
    pub files: Vec<PathBuf>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub chain: String,
    pub generation: String,
    pub processor: String,
    pub mode: String,
    pub workers: u32,
    pub gpu_workload: u32,
    pub target: u32,
    pub slot: usize,
    pub lists: Vec<Slot>,
    pub scope: String,
    pub prefix: String,
    pub suffix: String,
    pub direct: String,
    pub custom: String,
    pub only: bool,
    pub leet: bool,
    pub min_length: u32,
    pub rank: u32,
    pub repeat: u32,
    pub ignore_repeats: bool,
    pub overflow: u32,
    pub overflow_limit: u32,
    pub fit: bool,
    pub overflow_source: String,
    pub overflow_scope: String,
    pub overflow_min: u32,
    pub overflow_leet: bool,
    pub overflow_ignore: bool,
    pub overflow_words: String,
    pub best: bool,
    pub packs: Vec<String>,
    pub styles: Vec<String>,
    pub forest: bool,
    pub library: bool,
    pub single: bool,
    pub import_export: bool,
    pub auto_confirm_import_delete: bool,
    pub chance: u32,
    pub result_filters: Value,
    pub saved_filters: Value,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            chain: "btc".into(),
            generation: "private-key".into(),
            processor: "all".into(),
            mode: "exact".into(),
            workers: 2,
            gpu_workload: 100,
            target: 20,
            slot: 0,
            lists: vec![Slot::default(); 5],
            scope: "any".into(),
            prefix: String::new(),
            suffix: String::new(),
            direct: String::new(),
            custom: String::new(),
            only: true,
            leet: true,
            min_length: 3,
            rank: 0,
            repeat: 0,
            ignore_repeats: false,
            overflow: 0,
            overflow_limit: 10000,
            fit: true,
            overflow_source: "builtin".into(),
            overflow_scope: "any".into(),
            overflow_min: 3,
            overflow_leet: true,
            overflow_ignore: false,
            overflow_words: String::new(),
            best: false,
            packs: vec!["common".into(), "crypto".into()],
            styles: vec![],
            forest: false,
            library: true,
            single: false,
            import_export: false,
            auto_confirm_import_delete: false,
            chance: 50,
            result_filters: Value::Null,
            saved_filters: Value::Null,
        }
    }
}
impl Settings {
    pub fn load(path: &Path) -> Self {
        let mut s: Self = fs::read(path)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        s.lists.resize_with(5, Slot::default);
        s.slot = s.slot.min(4);
        s
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = File::create(&tmp)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.sync_all()?;
        drop(file);
        let wide = |p: &Path| {
            p.as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<u16>>()
        };
        if unsafe {
            MoveFileExW(
                wide(&tmp).as_ptr(),
                wide(path).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}
type Pipe = Arc<Mutex<BufWriter<ChildStdin>>>;
fn write(pipe: &Pipe, msg: &Value) -> io::Result<()> {
    let mut writer = pipe
        .lock()
        .map_err(|_| io::Error::other("Engine input closed"))?;
    serde_json::to_writer(&mut *writer, msg)?;
    writer.write_all(b"\n")?;
    writer.flush()
}
struct ProcessGroup(HANDLE);
impl ProcessGroup {
    fn assign(child: &Child) -> io::Result<Self> {
        unsafe {
            let group = Self(CreateJobObjectW(std::ptr::null(), std::ptr::null()));
            if group.0.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                group.0,
                JobObjectExtendedLimitInformation,
                &info as *const _ as _,
                std::mem::size_of_val(&info) as u32,
            ) == 0
                || AssignProcessToJobObject(group.0, child.as_raw_handle() as _) == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(group)
        }
    }
}
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
pub struct Engine {
    pipe: Pipe,
    pub events: mpsc::Receiver<Value>,
    tx: mpsc::Sender<Value>,
    child: Child,
    _group: ProcessGroup,
    cancelled: Arc<AtomicBool>,
    index_dir: Arc<tempfile::TempDir>,
    index_chain: Option<String>,
    sequence: u64,
    pending: Option<(Slot, Vec<(u64, SystemTime)>)>,
}
impl Engine {
    pub fn open(runtime: &Path, archive: &Path) -> io::Result<Self> {
        let mut child = Command::new(runtime.join("node.exe"))
            .arg("--no-warnings")
            .arg(runtime.join("worker.mjs"))
            .arg(archive)
            .env("XA_GPU_PYTHON", runtime.join("python/python.exe"))
            .env("PYTHONNOUSERSITE", "1")
            .env_remove("PYTHONHOME")
            .env_remove("PYTHONPATH")
            .env_remove("NODE_OPTIONS")
            .current_dir(runtime)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let group = match ProcessGroup::assign(&child) {
            Ok(g) => g,
            Err(e) => {
                let _ = child.kill();
                return Err(e);
            }
        };
        let pipe = Arc::new(Mutex::new(BufWriter::new(child.stdin.take().unwrap())));
        let (tx, events) = mpsc::channel();
        let sender = tx.clone();
        let output = child.stdout.take().unwrap();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(event) = serde_json::from_str(&line) {
                    if sender.send(event).is_err() {
                        return;
                    }
                }
            }
            let _ = sender.send(json!({"type":"offline","message":"Wallet engine closed."}));
        });
        Ok(Self {
            pipe,
            events,
            tx,
            child,
            _group: group,
            cancelled: Arc::new(AtomicBool::new(false)),
            index_dir: Arc::new(tempfile::tempdir()?),
            index_chain: None,
            sequence: 0,
            pending: None,
        })
    }
    pub fn send(&self, msg: Value) -> io::Result<()> {
        write(&self.pipe, &msg)
    }
    pub fn begin(&mut self, s: &Settings, preload: bool) -> io::Result<()> {
        let slot = if s.mode == "exact" {
            s.lists[s.slot].clone()
        } else {
            Slot::default()
        };
        let stamps = slot
            .files
            .iter()
            .map(|p| {
                let m = fs::metadata(p)?;
                Ok((m.len(), m.modified()?))
            })
            .collect::<io::Result<Vec<_>>>()?;
        self.index_chain = (s.mode == "exact" && s.processor != "cpu").then(|| s.chain.clone());
        let key = serde_json::to_string(&(&slot, &stamps, &self.index_chain))?;
        let mut settings = serde_json::to_value(s)?;
        settings.as_object_mut().unwrap().remove("lists");
        self.sequence += 1;
        self.pending = Some((slot, stamps));
        self.cancelled = Arc::new(AtomicBool::new(false));
        self.send(json!({"type":"begin","id":self.sequence,"settings":settings,"key":key,"preload":preload}))
    }
    pub fn load(&mut self, cached: bool) {
        let Some((slot, stamps)) = self.pending.take() else {
            return;
        };
        let pipe = self.pipe.clone();
        let tx = self.tx.clone();
        let cancel = self.cancelled.clone();
        let id = self.sequence;
        let index_chain = self.index_chain.clone();
        let dir = self.index_dir.clone();
        thread::spawn(move || {
            let read = || -> io::Result<()> {
                let mut device_index = None;
                if !cached {
                    if !slot.files.is_empty() || !slot.text.is_empty() {
                        for entry in std::fs::read_dir(dir.path())?.flatten() {
                            let _ = std::fs::remove_file(entry.path());
                        }
                    }
                    if index_chain.is_some() {
                        device_index = Some(DeviceIndex::new());
                    }
                    let typed: Vec<_> = slot
                        .text
                        .split(|c: char| c.is_whitespace() || c == ',')
                        .filter(|x| !x.is_empty())
                        .collect();
                    if let (Some(index), Some(chain)) = (&mut device_index, &index_chain) {
                        for word in &typed {
                            index.add(chain, word);
                        }
                    }
                    if !typed.is_empty() {
                        write(&pipe, &json!({"type":"words","id":id,"words":typed}))?
                    }
                    let total: u64 = stamps.iter().map(|v| v.0).sum();
                    let mut bytes = 0;
                    let mut last = std::time::Instant::now();
                    for (path, stamp) in slot.files.iter().zip(stamps) {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        let progress = |bytes| {
                            let _ = tx.send(
                                json!({"type":"reading","bytes":bytes,"total":total,"file":name}),
                            );
                        };
                        progress(bytes);
                        let file = File::open(path)?;
                        let mut reader = BufReader::with_capacity(256 * 1024, file);
                        let mut line = String::new();
                        let mut batch = Vec::with_capacity(8192);
                        loop {
                            if cancel.load(Ordering::Relaxed) {
                                return Ok(());
                            }
                            line.clear();
                            let count = reader.read_line(&mut line)?;
                            if count == 0 {
                                break;
                            }
                            bytes += count as u64;
                            let word = line.trim().trim_start_matches('\u{feff}').trim();
                            if !word.is_empty() {
                                if let (Some(index), Some(chain)) =
                                    (&mut device_index, &index_chain)
                                {
                                    index.add(chain, word);
                                }
                                batch.push(word.to_owned());
                            }
                            if batch.len() == 8192 {
                                write(&pipe, &json!({"type":"words","id":id,"words":batch}))?;
                                batch.clear();
                            }
                            if last.elapsed() > Duration::from_millis(250) {
                                progress(bytes);
                                last = std::time::Instant::now();
                            }
                        }
                        if !batch.is_empty() {
                            write(&pipe, &json!({"type":"words","id":id,"words":batch}))?;
                        }
                        progress(bytes);
                        let m = fs::metadata(path)?;
                        if (m.len(), m.modified()?) != stamp {
                            return Err(io::Error::other(
                                "Word file changed during loading. Start again.",
                            ));
                        }
                    }
                }
                if !cancel.load(Ordering::Relaxed) {
                    if !cached && index_chain.is_some() {
                        let _ = tx
                            .send(json!({"type":"finalizing","stage":"Writing GPU lookup index"}));
                    }
                    let index = match device_index {
                        Some(index) => Some(index.finish(dir.path())?),
                        None => None,
                    };
                    if !cancel.load(Ordering::Relaxed) {
                        write(&pipe, &json!({"type":"end","id":id,"index":index}))?;
                    }
                }
                Ok(())
            };
            if let Err(e) = read() {
                let _ = write(&pipe, &json!({"type":"cancel","id":id}));
                let _ =
                    tx.send(json!({"type":"notice","message":format!("List read failed: {e}")}));
            }
        });
    }
    pub fn stop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.pending = None;
        let _ = self.send(json!({"type":"cancel","id":self.sequence}));
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
        let _ = self.send(json!({"type":"quit"}));
        let deadline = std::time::Instant::now() + Duration::from_secs(12);
        while std::time::Instant::now() < deadline && matches!(self.child.try_wait(), Ok(None)) {
            thread::sleep(Duration::from_millis(50));
        }
    }
}
