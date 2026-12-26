# 在 Windows 上執行：三種做法

2026-12-27 查的資料。**還沒有任何一種實際跑過**，也還沒下載工具、同意授權或建 repo。

## 建議

用 **GitHub Actions**，放在私人 repo。不用在任何電腦上裝東西，Microsoft 的編譯工具已經在 GitHub 的機器裡，做好的程式下載到 Windows 電腦就能開。每月免費額度夠用。

如果不想把程式碼放上 GitHub，就在 **Windows 電腦上編譯**。之後要修只在 Windows 出現的問題，也是這個做法最快。

**不建議在 Mac 上編譯 Windows 版**：這台 Mac 只剩約 6 GB，放不下；語音也最可能在這裡卡住；做出來還是要拿到 Windows 電腦才能試。

## 比較

| | GitHub Actions | 在 Windows 電腦上編譯 | 在 Mac 上編譯 |
| --- | --- | --- | --- |
| 要裝什麼 | 不用裝 | Rust、Microsoft C++ Build Tools（含 Windows SDK） | `cargo-xwin`、LLVM、Microsoft 的 Windows 檔案 |
| 佔多少空間 | 你的電腦 0；做好的程式約 24 MB | 約 8–10 GB | 至少 4–5 GB |
| 要同意的授權 | 不用另外同意 | 安裝時同意 Microsoft 的條款 | 使用 `cargo-xwin` 就等於同意 Microsoft 的條款 |
| 含不含語音 | 含 | 含 | 不確定，沒有查到有人這樣做成功 |
| 費用 | 私人 repo 每月有 12 美元免費額度 | 免費 | 免費 |
| 你要做的事 | 同意建私人 repo、按一次執行、下載 | 裝兩個工具、執行一行指令 | 清出空間、同意安裝 |
| 主要風險 | 每改一次都要重跑一次，等比較久 | 要佔用你的 Windows 電腦 | 工具沒有保證 Mac 能用全部功能 |

三種做法編譯時都會自動下載語音元件（LiveKit 的 WebRTC，Windows 版 109 MB）。語音如果卡住，三種都可以先做不含語音的版本。

## GitHub Actions 的額度

- 免費方案的組織，私人 repo 每月有 **12 美元**的額度（以前寫成 2,000 分鐘）。Windows 機器每分鐘 0.010 美元，所以大約是 **1,200 分鐘**。
- 還不知道編譯一次要多久。如果是 30 分鐘，一次 0.30 美元，一個月可以跑 40 次左右。
- 額度用完、又沒有設定付款方式，就會停止執行，不會收費。
- 額度由組織裡所有私人 repo 共用。做好的檔案也算在共用的 500 MB 裡，所以設定成 5 天後自動刪除。
- 公開的 repo 免費，但這個專案的程式碼會被所有人看到。

設定檔已經寫好（`.github/workflows/windows.yml`，還沒跑過），只有手動按下才會執行。

## 授權要注意的地方

Microsoft 的 Build Tools 條款寫明，要有 Visual Studio Community、Professional 或 Enterprise 其中一種授權才能用。Rust 的說明寫 Community 版對個人、學術和開放原始碼免費。你以個人身分開發開放原始碼的 RiceCall，看起來符合，但這是我讀條款的理解，不是法律意見。用 GitHub Actions 就不用自己安裝這套工具。

## 選了之後怎麼做

**GitHub Actions**

1. 你同意建立私人 repo，並決定放在組織還是個人帳號。
2. 推上程式碼，在 GitHub 按 Actions → Windows → Run workflow。
3. 跑完後在同一頁最下面下載 `ricecall-rust-windows`，解壓縮後打開。
4. 程式沒有簽章，Windows 可能會顯示「Windows 已保護您的電腦」，按「其他資訊」→「仍要執行」。

**在 Windows 電腦上編譯**

1. 到 <https://rustup.rs> 安裝 Rust。它會問要不要一起裝 Microsoft 的工具，選要；自己裝的話勾「使用 C++ 的桌面開發」。
2. 把專案複製過去，不要複製 `target`、`reference` 和 `shots`。剩下的壓縮後約 3.5 MB。
3. 在專案資料夾執行 `cargo build --release`。
4. 程式在 `target\release\ricecall-rust.exe`。

## 已經準備好的部分

- 帳號密碼加密、開機自動啟動的 Windows 程式碼通過型別檢查，但沒有執行過。
- 整個專案還沒有為 Windows 完整檢查過，因為加密元件的 C 程式碼需要 Microsoft 的工具。第一次編譯可能會有要修的地方。
- 語音元件在 Windows 需要的連結設定已經加在 `.cargo/config.toml`，和 LiveKit 官方的設定相同。
- 播放影片需要 WebView2。Windows 11 內建；Windows 10 通常也有，沒有的話要另外安裝。

## 數字從哪裡來

- 額度與價格：[GitHub Actions 計費](https://docs.github.com/en/billing/concepts/product-billing/github-actions)、[每分鐘價格](https://docs.github.com/en/billing/reference/actions-runner-pricing)。
- GitHub 的 Windows 機器已裝 Visual Studio 2022 和 Rust：[機器內容](https://github.com/actions/runner-images/blob/main/images/windows/Windows2022-Readme.md)。
- 要裝的元件與 Community 授權：[rustup 的說明](https://rust-lang.github.io/rustup/installation/windows-msvc.html)；Build Tools 條款：[Microsoft](https://visualstudio.microsoft.com/license-terms/vs2022-ga-diagnosticbuildtools/)。
- Windows 電腦的 8–10 GB 是估計：Build Tools 4–6 GB（[Rust 論壇使用者的回報](https://users.rust-lang.org/t/installing-microsoft-c-build-tools/133170)，不是官方數字），加上 Rust 和編譯暫存約 4 GB（照這台 Mac 的用量）。
- Mac 的 4–5 GB 也是估計：Windows 檔案約 0.6 GB（從 [xwin 的說明](https://github.com/Jake-Shadle/xwin)加總），編譯暫存 2.3 GB，其餘是 LLVM。[cargo-xwin 的說明](https://github.com/rust-cross/cargo-xwin)要求在 macOS 安裝 LLVM。
