# kb_mouse_tester

<p align="center">
  <img src="kb_mouse_tester.png" width="128" alt="Wei的網路小工具圖示">
</p>

A testing utility for US (Taiwan) keyboards and mice.  
適用於美式鍵盤（臺灣）與滑鼠的輕量測試小工具，使用 Rust 與 `eframe` 開發。

## 下載與使用 (Download)

一般 Windows 使用者免安裝環境，請前往 [Releases 頁面](https://github.com/Wei-jdjh/kb_mouse_tester/releases/latest) 下載最新的 `.zip` 壓縮檔（例如 `kb_mouse_tester-v0.0.1-windows.zip`）。

下載完成後，請**先解壓縮**，再雙擊資料夾內的 `kb_mouse_tester.exe` 即可直接執行。

*(首次開啟若出現 Windows SmartScreen 警告，請點選「其他資訊」→「仍要執行」。)*

## 功能特色 (Features)

- **鍵盤測試**：針對 US (Taiwan) 實體配置設計，即時顯示按鍵觸發狀態。
- **滑鼠測試**：偵測滑鼠按鍵點擊與操作反應。
- **輕量原生應用**：基於 Rust 與 Windows 原生 API (`windows-sys`) 建置，啟動快速、免安裝多餘環境。

## 系統需求 (Requirements)

- Windows 作業系統（專案依賴 `windows-sys`）
- [Rust 工具鏈](https://www.rust-lang.org/)（僅從原始碼編譯時需要）

## 如何建置與執行 (Build & Run)

1. 下載此儲存庫：
   ```bash
   git clone https://github.com/Wei-jdjh/kb_mouse_tester.git
   cd kb_mouse_tester
   ```

2. 開發模式執行：
   ```bash
   cargo run
   ```
   
3. 編譯最佳化執行檔（Release）：
   ```bash
   cargo build --release
   ```

## 授權條款 (License)
本專案採用 [MIT License](LICENSE) 授權。
