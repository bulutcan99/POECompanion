# Arayüz önizlemesi

`index.html` gerçek arayüzü (`ui/`) sahte bir backend ile tarayıcıda açar; Tauri derlemeden tasarım denemek için.

`fixture.js` gerçek craft motorunun çıktısıdır. Yeniden üretmek için (`src-tauri` içinde):

```powershell
$env:FIXTURE_OUT = "../tools/ui-preview/fixture.js"; cargo test dump_ui_fixture -- --ignored
```

İsteğe bağlı: `$env:PRICES` ile uygulamanın fiyat önbelleği (`prices-cache.json`) verilirse gerçek fiyatlar kullanılır.

`index.html` dosyasını `ui/index.html` değişince güncelleyin (yalnızca script/style yolları farklıdır).
