const $ = id => document.getElementById(id);
const invoke = window.__TAURI__.core.invoke;
let muted = false;

function sendControls() {
  invoke('controls', {trim: 0, cut: 0, muted})
    .catch(error => $('feedback').textContent = String(error));
}

$('mute').onclick = () => {
  muted = !muted;
  $('mute').setAttribute('aria-pressed', String(muted));
  $('mute').textContent = muted ? 'Sesi aç' : 'Sessize al';
  sendControls();
};

$('refresh').onclick = async () => {
  const b = $('refresh');
  b.disabled = true;
  try { await invoke('refresh_usb'); }
  catch (error) { $('feedback').textContent = String(error); }
  setTimeout(() => { b.disabled = false; }, 1000);
};

$('driver').onclick = async () => {
  try {
    await invoke('download_driver');
    $('feedback').textContent = 'ZIP’i çıkarın, x64 kurulumunu yönetici olarak çalıştırıp Windows’u yeniden başlatın.';
  } catch (error) { $('feedback').textContent = String(error); }
};

async function tick() {
  try {
    const [s, levels] = await invoke('snapshot');
    // Gerçek veri yoksa çubuk sıfırda kalır; sahte animasyon yoktur.
    const db = s.live ? Math.max(...levels) : -60;
    $('model').textContent = s.model || 'Telefon bekleniyor';
    $('model').classList.toggle('none', !s.model);
    $('stUsb').classList.toggle('on', Boolean(s.model));
    $('stMic').classList.toggle('on', Boolean(s.live));
    $('stOut').classList.toggle('on', Boolean(s.routed));
    $('note').textContent = s.note || 'USB bağlantısı bekleniyor. Telefonu takın ve kilidini açın.';
    $('note').title = $('note').textContent;
    $('driver').hidden = !s.missing;
    if (!s.missing) $('feedback').textContent = '';
    $('fill').style.width = Math.max(0, Math.min(100, (db + 60) / 60 * 100)) + '%';
    $('db').textContent = db <= -60 ? '−∞ dB' : db.toFixed(1) + ' dB';
  } catch (error) {
    $('note').textContent = String(error);
  }
  setTimeout(tick, 45);
}

sendControls();
tick();
