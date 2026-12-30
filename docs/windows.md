# Windows 版

Windows 版由 GitHub Actions 編，也可以在 Windows 電腦上自己編。

2026-12-29 起在 Windows 10 22H2 上試過兩次，結果和還沒看過的部分見「[在 Windows 上試的結果](#在-windows-上試的結果)」。

## 由 Actions 編

每次推到 `main` 都會自動測試和編譯，也可以手動執行：Actions → Windows → Run workflow。

1. 打開那一次執行的頁面，最下面的 Artifacts 有 `ricecall-rust-windows-<commit 前 7 碼>`，保留 14 天。下載要先登入 GitHub。
2. 解壓縮後是一個檔案 `ricecall-rust-<commit 前 7 碼>.exe`，直接打開就能用。檔案大小和 SHA-256 寫在同一頁的摘要裡。

測試和編譯是兩個分開的工作，測試失敗時還是會有程式可以下載，所以下載前先看測試有沒有通過。

## 自己編

| 工具 | 說明 |
| --- | --- |
| Rust | 從 <https://rustup.rs> 安裝，選預設的 MSVC 版。需要 1.92 以上，Actions 用的是 1.101.0 |
| Microsoft C++ Build Tools | 2022 或更新的版本，勾「使用 C++ 的桌面開發」，會包含編譯器和 Windows SDK。已經裝 Visual Studio 並選了這一項就不用再裝 |

- 空間約 8–10 GB，這是估計：Build Tools 4–6 GB，Rust 和編譯暫存約 4 GB。
- 第一次編譯要能連上 crates.io 和 GitHub。語音元件（LiveKit 的 WebRTC，Windows 版壓縮檔 109 MB）會自動下載。
- Build Tools 的條款寫明，要有 Visual Studio Community、Professional 或 Enterprise 其中一種授權才能用。Rust 的說明寫 Community 版對個人、學術和開放原始碼免費。這是讀條款的理解，不是法律意見。

放在路徑很短的資料夾。編譯會產生很長的路徑，放太深可能超過 Windows 的 260 字限制。

```powershell
git clone https://github.com/NerdyHomeReOpen/RiceCallRust.git C:\RiceCallRust
cd C:\RiceCallRust
cargo test --locked
cargo build --release --locked
```

記憶體只有 8 GB 時再加 `-j 2`。程式是 `target\release\ricecall-rust.exe`，只有這一個檔案，複製到別的地方也能開。

## 打開程式

直接打開是假資料，隨便輸入帳號密碼就能登入。加 `--server` 會連到測試服務，只接受同一台電腦的 `localhost`。

播影片需要 WebView2。Windows 11 內建；Windows 10 通常也有，沒有的話要另外安裝。

設定和 WebView2 的檔案都放在 `%APPDATA%\RiceCallRust`；設了環境變數 `RICECALL_RUST_DATA` 時改放那個資料夾。錄音和 App 一樣存到「文件」。

程式沒有簽章，在別台電腦打開時，Windows 可能會顯示「Windows 已保護您的電腦」。

## 編譯失敗時

| 看到什麼 | 怎麼做 |
| --- | --- |
| `link.exe not found` | 沒有裝 C++ Build Tools，或裝完沒有重開終端機 |
| `webrtc-sys` 或 `livekit` 的錯誤 | 先編不含語音的版本，確認其他部分正常：`cargo build --release --locked --no-default-features --features video` |
| 下載 WebRTC 失敗 | 從錯誤訊息裡的網址自己下載、解壓縮，再把環境變數 `LK_CUSTOM_WEBRTC` 設成解開後的 `win-x64-release` 資料夾 |
| 連結時說 C 執行階段不一致（`MT_StaticRelease`、`MD_DynamicRelease`） | `.cargo/config.toml` 的 `+crt-static` 沒有生效。環境變數 `RUSTFLAGS` 會蓋過這個設定，先清掉 |

## 在 Windows 上試的結果

第一次試的是 commit `65fd51f`，第二次是 `5555e52`，都是 Windows 10 22H2，顯示比例 100% 和 125%，第二次加上 150%。沒有當掉，也沒有錯誤訊息。

正常的：打開與關閉、各頁面、拖動與調整大小、連續重開 5 次大小不變、選單位置、系統匣、設定保存、試聽、錄音檔、中文輸入法、麥克風。

記憶體：登入 61 MB、首頁 88 MB、語音群 92 MB。

第一次找到的問題，第二次確認修好了：

| 問題 | 原因 | 改法 |
| --- | --- | --- |
| 影片只有聲音，沒有畫面 | 主視窗的外框是一張蓋滿視窗的圖，只有邊線有顏色。程式把整張當成蓋住影片的東西，影片因此全部被挖掉 | 只有邊線的外框不算蓋住 |
| 第一次打開時視窗是透明的，滑鼠移上去才出現 | 沒有完全確定。只有第一次打開會在同一格畫出兩個視窗（登入和「關於」），之後就停止重畫 | 「關於」晚半秒才打開；每個視窗出現後連續畫一秒 |
| 彈窗的輸入框選單按「貼上」沒有反應 | eframe 只在主視窗處理貼上的要求 | 直接讀剪貼簿 |
| 視窗最大化時，自動隱藏的工作列叫不出來 | Windows 把沒有系統外框的最大化視窗當成全螢幕程式 | 照微軟文件，在視窗上標記 `NonRudeHWND` |
| 中文字比 App 淡而且糊 | 小字用外框畫會變灰 | 字型裡有同樣大小的點陣字就用點陣字 |

WebView2 的檔案原本寫在程式旁邊，已經改放進程式的資料夾，還沒有確認。

第二次找到的問題都改了，**還沒有在 Windows 上重試**：

| 問題 | 原因 | 改法 |
| --- | --- | --- |
| 畫面整體低 1 px | winit 為了讓沒有外框的視窗有陰影，把內容往下移 1 px，最上面一列是系統的線 | 沒有最大化時，整個畫面往上畫 1 px |
| 顯示比例 150% 或字體大小 14 時沒有粗體 | 新細明體和宋體沒有粗體的字，這兩種大小也沒有點陣字 | 把外框加粗 |
| 英文和數字是灰的，寬度也不同 | 只有中文用點陣字 | 英文和數字也用；字型沒附的字，把外框畫成全黑，寬度取整數 |
| 粗體的字距太窄 | 加粗後沒有加寬 | 每個字多 1 px |
| 斜體是灰的 | egui 把字的圖歪著畫 | 傾斜外框之後再畫成全黑 |
| 剛點進輸入框就全選、貼上，舊的數字還在 | egui 在同一格裡先處理按鍵、後處理滑鼠，全選因此被點擊取消 | 點擊之後的按鍵留到下一格 |

點陣字：顯示比例 100% 和 125% 的一般文字（12 和 15 px）都有，字體大小 14 和 150%（18 px）沒有，照舊用外框畫。

### 150% 的 ClearType

還沒做。Windows 在這個大小會用螢幕像素的紅、綠、藍三條分開畫，所以比較清楚。要做的話得改兩個地方：

1. `src/strikes.rs`：字的外框用三倍寬度畫，每個像素留下三個濃度，不是一個。
2. egui 的顯示卡程式：現在每個像素只有一個透明度，紅、綠、藍一起混色。三個濃度要分開混色，需要自己的 shader，並且只能用在不透明的底色上。這一步比較大。

還沒看過的：

| 項目 | 看什麼 |
| --- | --- |
| 縮放 | 顯示比例 150% 時，九宮格圖片的邊和 1px 的線有沒有斷掉或變糊 |
| 粗斜體、粗體的英數 | 照粗體和斜體的做法一起套用，還沒和 App 比過 |
| 記住密碼 | 登入時勾「記住密碼」，關掉再開還能登入（用 Windows 的 DPAPI 加密） |
| 開機自動啟動 | 寫在登錄檔 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`。試完記得關掉 |
| 語音 | 回音消除、混音 |

- 和 App 比較時，兩個都在 Windows 上開，用相同的顯示比例。在 Mac 上拍的截圖字型不同，不能直接拿來比。
- `.exe` 檔案本身還沒有圖示，在檔案總管裡是預設的樣子；視窗和工作列的圖示有設定。
- 一步一步要按什麼，可以照 [try-by-hand.md](try-by-hand.md)。

## 數字從哪裡來

- 要裝的元件與 Community 授權：[rustup 的說明](https://rust-lang.github.io/rustup/installation/windows-msvc.html)；Build Tools 條款：[Microsoft](https://visualstudio.microsoft.com/license-terms/vs2022-ga-diagnosticbuildtools/)。
- Build Tools 的 4–6 GB 是 [Rust 論壇使用者的回報](https://users.rust-lang.org/t/installing-microsoft-c-build-tools/133170)，不是官方數字；編譯暫存照 Mac 上的用量估計。
