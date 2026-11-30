# XA Wallet Generator

XA Wallet Generator is a native Windows Rust desktop application for generating Bitcoin, Solana, and Ethereum wallets. It loads word lists from disk on a background thread and uses the selected local processors. Both the interface and the search run without a browser, WebView, or HTTP server.

![Rust desktop generator with an empty wallet collection](docs/native-generator.png)

## Launch

Open `Start XA Wallet Generator.cmd`. On a fresh source checkout, the launcher prepares the Python dependencies and builds the app. The launcher stays open until the application exits. Setup, build and application output are saved in a dated file under `logs/` beside the launcher. On failure it prints the exit code and the path to a separate crash log. An interactive console waits at `Press Enter to exit...` after success, failure or cancellation. Use `--no-pause` for automation. Keep `wallet-runtime/` next to the executable. The runtime includes the existing verified OpenCL worker, wallet derivation and archive code, and their Node.js and Python interpreters. The packaged application needs a compatible NVIDIA OpenCL driver for GPU hunts. CPU hunts run independently of device detection success.

## Generate

Select a network and generation mode. Fast mode generates a fresh private key for each wallet. Recovery mode generates a recovery phrase and derives the first wallet on the existing network path. Bitcoin and Solana support GPU generation in both modes. Ethereum recovery uses CPU. Choose All GPUs, an individual GPU, GPU + CPU, or CPU workers. If the chosen GPU is unavailable, the application reports the problem and keeps the selection.

Use Exact list to select one of five independently saved slots. Attach one or more UTF-8 files with one target per line or enter exact words directly. The application streams the files in bounded batches, deduplicates the eligible entries, and starts generation after the last file has been read. Rust builds the compact GPU lookup table while reading the files. The OpenCL worker maps that table from disk and the host verifies each candidate against the complete targets. Unchanged targets can be reused during the same application session. Opening the app or attaching a file remembers its path. Choose **Load word list** to prepare the selected slot without generating wallets. The progress display shows the file, bytes read, percentage, and final indexing stage. **Start generating** reuses a prepared list or loads it first and starts automatically. After restarting, either action prepares the list again. List settings store file paths, so keep the original files available.

Bitcoin entries starting with `bc1q` match from the beginning of the generated native SegWit address. Complete 42-character entries require a valid checksum. Other entries match anywhere in the address payload with exact casing. Exact hunts continue until Stop. Exact word packs use the selected built-in dictionaries. Filtered hunt supports zones, word packs, direct words, end filters, casing, repeats, rarity, collection targets, keep-the-best, and rare overflow. Any wallet keeps the first generated wallets up to the selected target.

## Saved collection

Generated wallets are saved in the existing project-local `saved/` archive. The desktop app uses the same SQLite catalog, payload files, run totals, and exclusive writer lock as the browser version. Close the browser generator server before opening its archive in the native app. The Saved collection view supports search, filters, paging, import, export, reveal, and confirmed deletion. Exports include unencrypted private keys or phrases. Store the entire `saved/` directory together. The generator pages through search matches and rare finds separately. Clearing either live collection leaves the saved archive intact. The generator and Saved collection share the Dark and Forest appearance setting.

Browser-only preferences and browser-stored file attachments stay in the old browser profile. Attach the original text files to the native slots. Desktop settings persist in `native-settings.json`. The pre-migration browser application, its launcher, and its build files are under `xa backups/browser/`. Launching that backup uses its own relative archive location.

## Build

Building from source requires Windows, the Rust MSVC toolchain and Visual Studio C++ build tools, Node.js with `node:sqlite`, npm, and Python (tested with 3.12). The setup script prefers the Windows `py` launcher and also supports `python` on PATH. For a manual rebuild, run `Setup GPU.cmd --prepare` from Command Prompt, then `.gpu-venv\Scripts\python.exe 1.Build.py --no-pause`. The build compiles the Rust GUI, packages the local engine and its dependencies, and checks the packaged interpreters before replacing the installed app. Running the resulting application uses the bundled interpreters.

The Rust desktop and list reader are in `native/`. The shared cryptography, GPU kernels, matcher, and archive code are in `engine/`. The bundled distributions retain their own license notices.

## License

XA Wallet Generator is licensed under [AGPL-3.0-or-later](LICENSE). See the [OpenCL implementation notices](engine/gpu/THIRD_PARTY.md) and [word-list licenses](docs/licenses/) for third-party terms.
