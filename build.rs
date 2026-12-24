fn main() {
    if cfg!(target_os = "windows") {
        let mut res = winresource::WindowsResource::new();
        // 設定執行檔圖示
        res.set_icon("app.ico");

        // 設定 Windows 檔案內容 -> 詳細資料 的欄位
        res.set("ProductName", "鍵盤滑鼠測試工具");
        res.set("FileDescription", "鍵盤滑鼠測試工具");
        res.set("CompanyName", "新北市立正德國民中學 林明緯");
        res.set(
            "LegalCopyright",
            "Copyright © 2026 林明緯. All Rights Reserved.",
        );
        res.set("FileVersion", "0.0.1");
        res.set("ProductVersion", "0.0.1");

        res.compile()
            .expect("無法編譯 Windows 資源檔 (icon / 版權資訊)");
    }
}
