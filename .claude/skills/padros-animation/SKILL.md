---
name: padros-animation
description: Padros Animation Engine (pae) ile hikâyeden 9:16 çizgi film üretir - hikâye, ses, kamera, sahne betiği, denetim. "padros animation", "pae ile video yap", "bu motorla short üret" dendiğinde ya da bir hikâye klasöründe scene.rhai düzenlenirken kullan.
---

# Padros Animation Engine

Komutlar depo kökündeki `target/release/pae` ile çalışır; yoksa `cargo build --release`. Sahne dili: `SAHNE.md`. Komutlar ve ses yolları: `README.md`.

1. **Hikâye.** Tuhaf görünen ama akıllıca bir hareketle aç, neyin tehlikede olduğunu tek nefeste söyle, tırmandır, tersine çevir, açılıştaki nesneye dön. `story.md` ve yalnız anlatımı içeren `script.txt` yaz. Gerçekle kurguyu ayır. **Onay bekle.**
2. **Ses.** Önce `--local` ya da `align`. ElevenLabs metni/kaydı dışarı gönderir; kullanmadan önce sor, anahtarı sohbette isteme. Ses onaylanınca sözcük zamanlarına dokunma; görüntü sese uyar.
3. **En zor plan.** Kameranın nerede başladığını, neyi izlediğini, hangi sözcükte nerede olacağını `brief.md`ye yaz. Yalnız o planı kodla: `still`, sonra `render --shot AD`. **Onay bekle.**
4. **Gözden geçir.** `sheet` çıktısına gerçekten bak: görüntü hangi saniyede hikâyenin gerisinde kalıyor?
5. **Ölç.** `check` geçmeden iş bitmiş sayılmaz. Sınırı gevşetme, sahneyi düzelt. Ölçüsü olmayan bir kusur bulunursa önce onu ölçecek bir yol ekle.
6. **Teslim.** Taslak onaylanınca `--quality preview`; 4K yalnız istenirse. Hiçbir yere yükleme.
