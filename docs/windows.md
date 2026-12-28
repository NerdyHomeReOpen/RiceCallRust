# 在 Windows 上編譯與檢查

在 **Windows 電腦上編譯**。GitHub 的免費分鐘數已經用完，所以不用 GitHub Actions（`.github/workflows/windows.yml` 留著，沒有跑過）。
也不在這台 Mac 上做：磁碟不夠，而且做出來還是要在 Windows 上試。

**還沒有在 Windows 上編譯完成過，也沒有執行過。** 目前只在 Mac 上做過 Windows 的型別檢查，見「[已經檢查過的](#已經檢查過的)」。

## 要裝什麼

| 工具 | 說明 |
| --- | --- |
| Rust | 從 <https://rustup.rs> 安裝，選預設的 MSVC 版。需要 1.92 以上，這台 Mac 用的是 1.101.0 |
| Microsoft C++ Build Tools | 2022 或更新的版本，勾「使用 C++ 的桌面開發」，會包含編譯器和 Windows SDK。已經裝 Visual Studio 並選了這一項就不用再裝 |
| WebView2 | 只有播影片需要。Windows 11 內建；Windows 10 通常也有 |

- 空間約 8–10 GB，這是估計：Build Tools 4–6 GB，Rust 和編譯暫存約 4 GB。
- 第一次編譯要能連上 crates.io 和 GitHub。語音元件（LiveKit 的 WebRTC，Windows 版壓縮檔 109 MB）會自動下載。
- Build Tools 的條款寫明，要有 Visual Studio Community、Professional 或 Enterprise 其中一種授權才能用。Rust 的說明寫 Community 版對個人、學術和開放原始碼免費。這是讀條款的理解，不是法律意見。

## 步驟

1. 在 Mac 上把專案包成一個檔案（約 4 MB，含 commit 記錄，不含 `target`、`reference`、`shots`）：

   ```sh
   git bundle create RiceCallRust.bundle main
   ```

2. 把檔案拿到 Windows 電腦，放在路徑很短的資料夾。編譯會產生很長的路徑，放太深可能超過 Windows 的 260 字限制。

   ```powershell
   git clone C:\RiceCallRust.bundle C:\RiceCallRust
   cd C:\RiceCallRust
   ```

3. 編譯並測試。一次只做一種，記憶體只有 8 GB 時再加 `-j 2`。

   ```powershell
   cargo test --locked
   cargo build --release --locked
   ```

4. 程式是 `target\release\ricecall-rust.exe`，只有這一個檔案，複製到別的地方也能開。直接打開是假資料；要連測試服務就加 `--server`，只接受同一台電腦的 `localhost`。

程式沒有簽章，在別台電腦打開時，Windows 可能會顯示「Windows 已保護您的電腦」。

## 編譯失敗時

| 看到什麼 | 怎麼做 |
| --- | --- |
| `link.exe not found` | 沒有裝 C++ Build Tools，或裝完沒有重開終端機 |
| `webrtc-sys` 或 `livekit` 的錯誤 | 先編不含語音的版本，確認其他部分正常：`cargo build --release --locked --no-default-features --features video` |
| 下載 WebRTC 失敗 | 從錯誤訊息裡的網址自己下載、解壓縮，再把環境變數 `LK_CUSTOM_WEBRTC` 設成解開後的 `win-x64-release` 資料夾 |
| 連結時說 C 執行階段不一致（`MT_StaticRelease`、`MD_DynamicRelease`） | `.cargo/config.toml` 的 `+crt-static` 沒有生效。環境變數 `RUSTFLAGS` 會蓋過這個設定，先清掉 |

## 要在 Windows 上看的

這些部分在 Windows 上完全沒有執行過：

| 項目 | 看什麼 |
| --- | --- |
| 字型 | 繁體用新細明體、簡體用宋體，12px。Windows 上的 Chrome 在這個大小會用字型內附的點陣字；這一版一律用外框畫，所以字會比 App 模糊或細。文字粗細只在 macOS 上照 Chrome 調過 |
| 縮放 | 顯示比例 100%、125%、150% 時，九宮格圖片的邊和 1px 的線有沒有斷掉或變糊 |
| 視窗 | 無邊框視窗能不能拖動、從邊緣調整大小、最大化後不蓋住工作列 |
| 記住密碼 | 登入時勾「記住密碼」，關掉再開還能登入（用 Windows 的 DPAPI 加密） |
| 系統匣 | 圖示、選單、關閉時縮到系統匣再打開 |
| 開機自動啟動 | 寫在登錄檔 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`。試完記得關掉 |
| 影片 | YouTube 卡片能播放，捲動時跟著移動 |
| 語音 | 麥克風、喇叭、回音消除、混音 |

- 和 App 0.5.2 比較時，兩個都在 Windows 上開，用相同的顯示比例。在 Mac 上拍的截圖字型不同，不能直接拿來比。
- `.exe` 檔案本身還沒有圖示，在檔案總管裡是預設的樣子；視窗和工作列的圖示有設定。
- 一步一步要按什麼，可以照 [try-by-hand.md](try-by-hand.md)。

## 已經檢查過的

2026-12-29 在 Mac 上：

- `cargo check --target x86_64-pc-windows-msvc`，含語音與影片：通過，沒有警告。不含語音也通過。
- 這只檢查 Rust 的部分。C 和 C++ 的部分（加密元件 `ring`、語音元件 `webrtc-sys`）用一個不做事的假編譯器代替，也沒有連結，所以第一次真的編譯時，問題最可能出在這兩個元件或連結。

## 數字從哪裡來

- 要裝的元件與 Community 授權：[rustup 的說明](https://rust-lang.github.io/rustup/installation/windows-msvc.html)；Build Tools 條款：[Microsoft](https://visualstudio.microsoft.com/license-terms/vs2022-ga-diagnosticbuildtools/)。
- Build Tools 的 4–6 GB 是 [Rust 論壇使用者的回報](https://users.rust-lang.org/t/installing-microsoft-c-build-tools/133170)，不是官方數字；編譯暫存照這台 Mac 的用量估計。
