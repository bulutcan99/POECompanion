# PoE Companion

[![CI](https://github.com/bulutcan99/POECompanion/actions/workflows/ci.yml/badge.svg)](https://github.com/bulutcan99/POECompanion/actions/workflows/ci.yml)
[![Sürüm](https://img.shields.io/github/v/release/bulutcan99/POECompanion?include_prereleases)](https://github.com/bulutcan99/POECompanion/releases)
[![Lisans: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Path of Exile 2 için ücretsiz, açık kaynak craft danışmanı ve fiyat overlay'i.** Oyunda item'ı kopyala, kısayola bas. PoE Companion item satılır mı, craft'a değer mi, sıradaki en mantıklı adım ne, kaça mal olur ve tutma şansı ne, söyler.

<p>
  <img src="docs/images/item-analysis.jpg" alt="Item analizi: karar, mod tier'ları, sıradaki craft adımları" height="420">
  <img src="docs/images/craft-planner.jpg" alt="Craft planlayıcı: slot, hedef, base, ilvl ve adım adım rotalar" height="420">
</p>

[English README](README.md)

## Neden
Mevcut overlay'ler fiyat kontrolü yapar ve mod listesi gösterir. Yeni oyuncunun asıl sorusu ise şudur: "Elimdeki bu item ile **şimdi ne yapmalıyım**?" PoE Companion bu soruyu item'a özel cevaplar:

- **Tek satırlık karar:** SAT / CRAFT / DENE / VENDOR, gerekçesiyle.
- **Mod tablosu:** her modun tier'ı (T2/8), değer aralığındaki yeri (%), hedefe uyup uymadığı. Basit `Ctrl+C` kopyasında da çalışır.
- **Sıradaki adımlar:** maliyete ve olasılığa göre sıralı. Omen'li Exalt, Abyss kemiği (Desecrate), Perfect Essence, Whittling (silinecek modu kesin hesaplar), taraf omen'li Annul, Reforging, Fracturing. Her adımda canlı fiyat ve isabet başına beklenen maliyet yazar.
- **Craft rotaları:** her slot için topluluk rehberlerinden derlenmiş ucuz → pahalı rotalar; her biri kaynağıyla. Item'ın hangi adımda olduğunu işaretler.
- **Hedef → rota:** yapmak istediğin item'ın ekran görüntüsünü (ya da metnini) yapıştır: alınacak base ve item level, sonra hangi orb, omen, essence ve kemiğin hangi sırayla kullanılacağı, her adımın şansı ve beklenen maliyetiyle. Görüntüyü Windows'un kendi OCR'ı bilgisayarında okur.
- **Elimdekini dönüştür:** elindeki rare item'ı (6 modu dolu olsa da) yapıştır, hangi modların kalacağını ve diğerlerinin yerine ne istediğini seç; ortalamada en ucuz rotayı, iyi bir modu kaybetme riski dahil, sıfırdan yapmanın maliyetiyle yan yana gör.
- **Craft planlayıcı:** slot, hedef, base ve ilvl seç; hangi modların hangi tier'a kadar gelebildiğini gör.
- **Unique fiyatı:** kopyaladığın unique'in poe.ninja fiyatı; base (ör. Runemastered) ve corruption'a göre eşleşir, ilan sayısıyla birlikte.
- **Trade'de ara:** item'ın iyi modlarıyla doldurulmuş resmi trade aramasını tarayıcında açar.
- **Fiyatlar:** mekanik ödüllerinin tier'ı ve değeri; currency dönüşümlerinin anlık kârı.
- **Rehber:** deneyimli oyuncuların bildikleri, dört bölümde: para kazanma, işaretleyerek ilerlediğin endgame yol haritası, leveling ve yeni başlayana uygun buildler, loot (neyi toplamalı, rare'i ne değerli yapar). PoE2 1.0 için, kaynaklı. Leveling bölümü vendor arama metni de üretir: hareket hızı, resist ya da +skill seviyesi işaretle, metni vendor penceresine yapıştır.
- **Giydiğinle karşılaştırma:** giydiğin item'ı tek tıkla kaydet; o yuva için kopyaladığın sonraki item *Tak / Sana kalmış / Takma* kararını, kazandığın ve kaybettiğin değerlerle birlikte alır.
- **Leveling'de tek iş:** act'inde sıradaki iş büyük yazıyla durur, yaptıkça işaretlersin. İstersen act'ini oyunun log dosyasından takip eder.
- **Waystone kontrolü:** bir Waystone kopyala: her mod ölümcül / zor / can sıkıcı / sorun yok diye nedeniyle işaretlenir, map tek satırlık bir karar alır ("2 ölümcül mod", "Aç"), modları kendin de ölümcül ya da sorun yok diye işaretleyebilirsin (işaretlersen ES build'ine ya da capli olmayan resist'lere göre). Ölümcül modsuz Waystone'ları stash'te vurgulayan arama metni de verir.
- **AI asistan** (isteğe bağlı): bir PoE koçuna her şeyi sor; PoE sitelerinde arar, canlı fiyatlara ve son item'ına bakar, craft rotasını uygulamanın kendi motoruyla çıkarır, build'ini yazarsan ona göre cevap verir ve kaynak gösterir. Oyunda: item'ın üstünde `Ctrl+C`, sonra `Ctrl+Shift+X`. Kendi Anthropic API anahtarınla çalışır.

## Kurulum
1. [Releases](https://github.com/bulutcan99/POECompanion/releases) sayfasından `PoECompanion-Setup-<sürüm>.exe` dosyasını indir.
2. Çalıştır. Yalnızca senin Windows kullanıcına kurulur, yönetici izni gerekmez. Kurulum dosyası henüz kod imzalı değil; Windows SmartScreen uyarırsa **Ek bilgi → Yine de çalıştır**. Her sürüm, indirmeyi doğrulayabilmen için SHA-256 değerini listeler.
3. Oyunu **Windowed Fullscreen** modunda, istemci dili İngilizce veya Türkçe olarak aç. Item'ın üzerine gel, `Ctrl+C` bas (`Ctrl+Alt+C` prefix/suffix bilgisini de kopyalar), sonra `Ctrl+Shift+D`.

Güncellemeler tek tık: uygulama GitHub Releases'i denetler, yeni sürüm çıkınca haber verir; **Güncelle**'ye basınca indirir, imzasını doğrular, kurar ve yeniden açılır.

## Güvenli tasarım
- [GGG'nin üçüncü parti araç politikasına](https://www.pathofexile.com/developer/docs#policy) uyar: oyunun belleğini okumaz, oyuna tuş veya fare girdisi göndermez. Oyunun log dosyasını yalnızca act takibini açarsan okur. Bir kısayol basışı panoyu bir kez okur, o kadar.
- Yalnızca fiyatlar için [poe.ninja](https://poe.ninja/poe2)'ya ve güncelleme denetimi için GitHub'a bağlanır; isteğe bağlı AI asistan ise yalnızca kendi anahtarınla ve sen sorduğunda Anthropic'e bağlanır. Telemetri yok, hesap yok.
- Trade API'sine istek atmaz; trade aramaları senin tarayıcında açılır.
- *Hedef → rota* için yapıştırdığın ekran görüntüsünü Windows'un yerleşik OCR'ı bilgisayarında okur; görüntü hiçbir yere yüklenmez.

> This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Dürüst sınırlar
- **Olasılıklar topluluk ağırlıklarına dayanır.** PoE2'nin oyun dosyalarında mod spawn ağırlıkları yok. Olasılıklar, [Craft of Exile](https://www.craftofexile.com/weightings)'ın yayınladığı ağırlıkları kullanır; bunları topluluk recombinator deneyleriyle ölçtü (recombine edilemeyen base'lerde trade ilanlarından tahmin etti). İyi tahminlerdir, oyun verisi değildir. Ağırlığı bilinmeyen base'lerde (kılıç, balta, pençe, hançer, flail ve STR/DEX/INT zırhlar dahil) mod ailesi sayısına ("3/12") düşülür.
- Rotalar ve bazı essence değerleri topluluk kaynaklıdır; uygulamada `topluluk`, `kurallardan türetildi` veya `doğrulanmadı` diye etiketlenir.
- Lig mekanikleri (Reforging, Bloodvial) Ayarlar'dan kapatılabilir.

## Dokümanlar
Kılavuzlar İngilizcedir: [docs/](docs/README.md). Katkı: [CONTRIBUTING.md](CONTRIBUTING.md). Değişiklikler: [CHANGELOG.md](CHANGELOG.md). Uygulamada **Ayarlar → Hakkında → Hata bildir** bir GitHub issue formu açar.

## Lisans
[MIT](LICENSE). Path of Exile, Grinding Gear Games'in ticari markasıdır.
