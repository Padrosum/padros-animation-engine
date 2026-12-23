# Padros Animation Engine

Hikâyeden 9:16 çizgi film: konturlu 3B karakterler, hareketli kamera, kar ve toz, sözcük sözcük altyazı, sentezlenmiş ses. Rust ve wgpu ile tek çalıştırılabilir dosya; Python, Blender ya da tarayıcı gerekmez.

```sh
cargo build --release
alias pae=$PWD/target/release/pae

pae doctor                                   # ekran kartı, ffmpeg, ses anahtarı
pae new hikayeler/deneme                     # örnekten başla (--from ilk-kar | kadro)
pae still hikayeler/deneme --at 0,1.5,5.3    # hızlı kareler
pae render hikayeler/deneme                  # 540p taslak
pae sheet hikayeler/deneme/out/draft.mp4     # saniyede bir kare
pae check hikayeler/deneme --video hikayeler/deneme/out/draft.mp4
pae render hikayeler/deneme --quality preview   # 1080p; final = 4K
```

Gerekenler: Rust 1.88+, `ffmpeg` ve `ffprobe`, Vulkan/Metal/DX12 destekli ekran kartı.

## Hikâye klasörü

| Dosya | İçerik |
|---|---|
| `scene.rhai` | Dünya, kamera, oyuncular ([SAHNE.md](SAHNE.md)) |
| `scene.wgsl` | İsteğe bağlı zemin ve boya kancaları |
| `voice.mp3`, `words.json` | Konuşma ve sözcük zamanları: `[{"w":"Kar","s":0.1,"e":0.4}]`; ikisi de isteğe bağlı |
| `out/` | Kareler, videolar, `checks.json`, `feet.json` |

## Ses

```sh
pae voice DIR --text script.txt --local http://127.0.0.1:8766   # OpenAI uyumlu yerel TTS
pae align DIR --audio kayit.wav --text script.txt               # kendi kaydın, internetsiz
pae voice DIR --text script.txt                                 # ElevenLabs; metni gönderir
pae voice DIR --audio kayit.mp3                                 # ElevenLabs; kaydı gönderir
```

İlk ikisi sözcük zamanlarını sesteki duraklardan ve hece yükünden **tahmin eder**. Örnek cümlede sözcük başları, bağımsız bir konuşma tanıyıcıya göre (sabit gecikmesi çıkarılınca) ortalama 0,07 sn, en çok 0,22 sn saptı. ElevenLabs için `ELEVENLABS_API_KEY` ortamda ya da `./.env` içinde olmalı. Bu komutlar `voice.mp3` ve `words.json` dosyalarının üzerine yazar.

## Ölçümler

`pae check` biri bile kalırsa 1 ile çıkar.

| Ölçüm | Sınır |
|---|---|
| kafa | Genişlik/yükseklik, karakterin `band` aralığında |
| kenar | Kenar ışığı yanındaki yanaktan en az %20 parlak |
| ayak | Basan ayak 1080×1920'de 2 pikselden az kayar |
| kamera | Tek kareye sıkışmış sarsım %5'in, dönüş 0,1°'nin altında |

## Özgün motorla ilişkisi

[nocodehack/animation-engine](https://github.com/nocodehack/animation-engine) (Python + ModernGL) projesinin yeniden yazımı. `tests/parity.rs` geometriyi, kamerayı, parçacıkları ve rastgele sayıları özgün motorun ürettiği `tests/reference.json` ile karşılaştırır.

Bilerek farklı olanlar:

- Sahneler Python yerine Rhai betiği; betik dosyaya, ağa ve sisteme erişemez.
- Çatı katmanları kademeli; özgününde aynı düzlemde titriyordu.
- İfade değişimi kare içinde karışmaz; özgününde iki yüz üst üste binebiliyordu.
- Altyazıda ğ, Ğ, ş, Ş, İ var; yazı tipinde bulunmadıkları için motor birleştiriyor.
- Kamera ölçümünde neredeyse sıfır sarsım (0,001 altı) yüzdeye çevrilirken 0,001 sayılır; özgünü düz giden kamerada sayısal gürültüyü hata sayıyordu.
- Yerel TTS ve çevrimdışı hizalama eklendi.
- `examples/avalanche` taşınmadı.

## Lisans

GPL-3.0-or-later ([LICENSE](LICENSE)). Uyarlandığı NoCodeHack Animation Engine Apache-2.0 lisanslıdır; metni [LICENSE-APACHE](LICENSE-APACHE), bildirimi [NOTICE](NOTICE) dosyasındadır ve yeniden yayımlarken ikisi de korunmalıdır. Yazı tipi Fredoka: SIL OFL 1.1 ([assets/OFL.txt](assets/OFL.txt)).
