# Exile Rehber

**Path of Exile 2 (1.0) için craft danışmanı ve fiyat overlay'i.** Item'ı kopyala, kısayola bas. Exile Rehber şunları söyler: item satılır mı, craft'a değer mi, sıradaki en mantıklı adım ne, kaça mal olur, tutma şansı ne.

[English below](#english)

## Neden

Mevcut overlay'ler fiyat kontrolü yapar ve mod listesi gösterir. Ama yeni oyuncunun asıl sorusu şudur: "Elimdeki bu item ile **şimdi ne yapmalıyım**?" Exile Rehber bu soruyu item'a özel cevaplar:

- **Tek satırlık karar:** SAT / CRAFT / DENE / VENDOR
- **Mod tablosu:** her modun tier'ı (T2/8), değer aralığındaki yeri (%), hedefe uyup uymadığı. Basit `Ctrl+C` kopyasında da çalışır.
- **Sıradaki adımlar:** maliyete ve olasılığa göre sıralı. Omen'li Exalt, Abyss kemiği (Desecrate), Perfect Essence + Crystallisation, Whittling (silinecek modu kesin hesaplar), taraf omen'li Annul, Reforging, Fracturing. Her adımda canlı fiyat ve "isabet başına beklenen maliyet" yazar.
- **Craft rotaları:** her slot için topluluk rehberlerinden derlenmiş ucuz → pahalı rotalar. Item'ın şu an hangi adımda olduğunu işaretler.
- **Craft planlayıcı:** slot, base ve ilvl seç. O ilvl'da hangi modların hangi tier'a kadar gelebildiğini ve rotaları gör.
- **Trade'de ara:** item'ın iyi modlarıyla filtrelenmiş resmi trade aramasını tarayıcında açar.
- **Mekanikler ve Fırsatlar:** mekanik ödüllerinin tier'ı ve değeri; currency dönüşümlerinin anlık kârı.
- Türkçe ve İngilizce arayüz, değiştirilebilir kısayollar, lig seçimi.

## Kullanım

1. Oyunu **Windowed Fullscreen** modunda aç; istemci dili İngilizce olmalı.
2. Item'ın üzerine gel, `Ctrl+C` bas. `Ctrl+Alt+C` prefix/suffix bilgisini de kopyalar, sonuç daha kesin olur.
3. `Ctrl+Shift+D` bas. Mekanikler sekmesi için `Ctrl+Shift+A`. İkisi de Ayarlar'dan değiştirilebilir.

## Güvenilirlik ve sınırlar

- Mod verisi [RePoE](https://github.com/repoe-fork/poe2) (oyun dosyalarından çıkarılmış), fiyatlar [poe.ninja](https://poe.ninja/poe2) kaynaklıdır.
- **Olasılıklar ağırlıksızdır.** RePoE 1.0 verisinde gerçek spawn ağırlıkları yok. "3/12" şu demektir: gelebilecek 12 mod ailesinden 3'ü hedefinize uyuyor. Oyunda yaygın modlar daha sık gelir, nadir olanlar daha seyrek.
- Rotalar ve bazı essence değerleri topluluk kaynaklıdır. Arayüzde `topluluk`, `kurallardan türetildi` veya `doğrulanmadı` diye etiketlenir.
- Lig mekanikleri (Reforging, Bloodvial) Ayarlar'dan kapatılabilir.

## Gizlilik ve GGG kuralları

- Telemetri yok. Uygulama yalnızca poe.ninja'ya (fiyat) bağlanır.
- Pano **yalnızca kısayola bastığında, bir kez** okunur. Oyuna tuş göndermez, belleği ya da oyun dosyalarını okumaz.
- Trade API'sine istek atmaz; trade linki senin tarayıcında açılır.

> This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Geliştirme

Gereken: Rust (MSVC araç zinciri) ve WebView2 (Windows 11'de kurulu gelir).

```powershell
cd src-tauri
cargo run           # geliştirme
cargo test          # testler
cargo install tauri-cli --version "^2"
cargo tauri build   # NSIS kurulum dosyası
```

> **LNK1104 / uzun yol hatası:** Proje yolu uzunsa linker başarısız olur. Projeyi kısa bir yola taşıyın ya da `$env:CARGO_TARGET_DIR = "C:\t\exile"` ayarlayın.

Arayüzü Tauri derlemeden denemek için [tools/ui-preview](tools/ui-preview/README.md) bölümüne bakın.

### Veriyi güncellemek

| Dosya | İçerik | Nasıl güncellenir |
|---|---|---|
| `data/moddb.json` | Base'ler, modlar, tier'lar (RePoE) | `tools/update-moddb.ps1 -Commit <sha> -Version <x.y.z>` |
| `data/trade_stats.json` | Trade stat id'leri | aynı betik |
| `data/archetypes.json` | Slot başına hedefler (hangi mod aileleri değerli) | elle |
| `data/essences.json` | Essence → mod eşlemesi | elle |
| `data/routes.json` | Craft rotaları | elle; `source` alanına kaynak yazın |
| `data/recipes.json`, `recipe_families.json` | Currency dönüşümleri | elle |
| `data/mechanics.json` | Mekanik ödül tier'ları | elle |

`cargo test`, archetype ve essence dosyalarındaki tüm aile adlarının `moddb.json` içinde gerçekten bulunduğunu doğrular. `recipes.json`, `recipe_families.json` ve `mechanics.json` derlemeden de değiştirilebilir: aynı adlı dosyayı `%APPDATA%\dev.exilerehber.app\` klasörüne koyun.

### Yapı

```
src-tauri/src/parser.rs    Ctrl+C / Ctrl+Alt+C metin çözücü
src-tauri/src/moddb.rs     mod veritabanı: base bulma, mod → tier tanıma, açık aileler
src-tauri/src/craft.rs     craft motoru: karar, sıradaki adımlar, olasılık, rotalar, planlayıcı
src-tauri/src/trade.rs     trade arama linki
src-tauri/src/prices.rs    poe.ninja + önbellek
src-tauri/src/advisor.rs   analiz birleştirici, dönüşüm kârı
src-tauri/src/settings.rs  ayarlar, kısayol çözümü
src-tauri/src/main.rs      Tauri komutları, global kısayollar, log
ui/                        arayüz (HTML/CSS/JS, i18n.js)
tools/                     veri üretici ve arayüz önizlemesi
```

Log dosyası ve veri klasörünün yolu Ayarlar → Hakkında bölümünde yazar.

## Lisans

[MIT](LICENSE). Path of Exile, Grinding Gear Games'in ticari markasıdır.

---

## English

**A crafting advisor and price overlay for Path of Exile 2 (1.0).** Copy an item and press the hotkey. Exile Rehber tells you whether to sell it or craft it, what the best next step is, what that step costs and how likely it is to hit.

- **One-line verdict:** SELL / CRAFT / TRY / VENDOR.
- **Mod table:** each mod's tier, its roll within the range, and whether it fits your goal. Works with a plain `Ctrl+C` copy.
- **Next steps:** ranked by cost and odds. Each step shows live prices and the expected cost per hit.
- **Craft routes:** cheap-to-expensive routes per slot, with the item's current step marked.
- **Planner:** pick a slot, base and item level to see which mods can roll and at which tiers.
- **Trade search:** opens a filtered official trade search in your browser.
- Turkish and English UI, rebindable hotkeys, league selection.

Odds are **unweighted**, because RePoE's 1.0 export has no real spawn weights. "3/12" means 3 of the 12 mod families that can roll fit your goal. There is no telemetry. The clipboard is read once per hotkey press. The app never sends keys to the game and never reads game memory or game files.

> This product isn't affiliated with or endorsed by Grinding Gear Games in any way.
