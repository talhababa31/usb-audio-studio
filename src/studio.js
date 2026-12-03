const $ = id => document.getElementById(id);
const invoke = window.__TAURI__.core.invoke;
let muted = false;
function syncControls() {
  const trim = Number($('trim').value);
  if ($('remember').checked) localStorage.setItem('studio.controls', JSON.stringify([trim, Number(document.querySelector('[name=cut]:checked').value)]));
  $('value').textContent = (trim > 0 ? '+' : '') + trim + ' dB';
  $('mute').setAttribute('aria-pressed', String(muted));
  $('mute').textContent = muted ? 'Sesi aç' : 'Sessize al';
  invoke('controls', {trim: Math.round(trim * 10), cut: Number(document.querySelector('[name=cut]:checked').value), muted})
    .catch(error => $('feedback').textContent = String(error));
}
$('trim').oninput = syncControls;
document.querySelectorAll('[name=cut]').forEach(radio => radio.onchange = syncControls);
$('mute').onclick = () => { muted = !muted; syncControls(); };
$('driver').onclick = async () => {
  try {
    await invoke('download_driver');
    $('feedback').textContent = 'ZIP’i çıkarın, x64 kurulumunu yönetici olarak çalıştırıp Windows’u yeniden başlatın.';
  } catch (error) { $('feedback').textContent = String(error); }
};
function paint(levels) {
  const ctx = $('screen').getContext('2d');
  ctx.clearRect(0,0,210,240);
  levels.forEach((db,ch) => {
    for (let n=0;n<24;n++) {
      ctx.fillStyle = n < (db+60)*24/60 ? (n>21?'#eebc78':'#84daee') : '#283849';
      ctx.fillRect(60+ch*50,210-n*8,39,5);
    }
    $(ch?'right':'left').value = db;
    $(ch?'rdb':'ldb').textContent = db<=-60?'−∞ dB':db.toFixed(1)+' dB';
  });
}
async function tick() {
  try {
    const [s, levels] = await invoke('snapshot');
    $('stage').classList.toggle('connected', Boolean(s.model));
    $('model').textContent = s.model || 'USB mikrofon';
    for (const [id,on] of [['linkUsb',!!s.model],['linkMic',s.live],['linkOut',s.routed]]) $(id).classList.toggle('on',!!on);
    $('usbState').textContent = [s.model,s.note].filter(Boolean).join(' · ');
    $('note').textContent = s.note || 'USB Bağlantısı Bekleniyor...';
    if (!$('driver').hidden && !s.missing) $('feedback').textContent = '';
    $('driver').hidden = !s.missing;
    paint(s.live ? levels : [-60,-60]);
  } catch (error) { $('note').textContent = String(error); }
  setTimeout(tick,45);
}
let selectedOutput='';
async function listOutputs() {
  try {
    const names=await invoke('output_names');
    const list=$('output');
    list.replaceChildren(new Option('Otomatik · VB-CABLE',''));
    for (const name of names) list.add(new Option(name,name));
    if(selectedOutput && !names.includes(selectedOutput)) list.add(new Option(selectedOutput+' · çevrimdışı',selectedOutput));
    list.value=selectedOutput;
  } catch(e){$('routeMsg').textContent=String(e);}
}
$('output').onchange=async()=>{
  const name=$('output').value;
  try {await invoke('choose_output',{name});selectedOutput=name;$('routeMsg').textContent=name||'Otomatik çıkış seçildi.';}
  catch(e){$('routeMsg').textContent=String(e);$('output').value=selectedOutput;}
};
$('repair').onclick=async()=>{
  const b=$('repair');b.disabled=true;
  try {await invoke('repair_usb');$('report').textContent='ADB yeniden başlatma istendi. Tarama tamamlanınca Windows USB tanısını açın.';}
  catch(e){$('report').textContent=String(e);}
  finally{setTimeout(()=>{b.disabled=false;},1500);}
};
function page(name) {
  if(name==='settings') listOutputs();
  for (const panel of ['studio','usb','settings']) $(panel).hidden = panel !== name;
  document.querySelectorAll('nav button').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.page===name)));
}
document.querySelectorAll('nav button').forEach(b=>b.onclick=()=>page(b.dataset.page));
$('refresh').onclick=async()=>{
  const b=$('refresh'); b.disabled=true; b.textContent='Taranıyor…';
  try {await invoke('refresh_usb');} catch(e){$('usbState').textContent=String(e);page('usb');}
  setTimeout(()=>{b.disabled=false;b.textContent='↻ Yenile';},1000);
};
$('diagnose').onclick=async()=>{
  $('diagnose').disabled=true;$('report').textContent='Windows aygıtları okunuyor…';
  try {$('report').textContent=await invoke('device_report');}
  catch(e){$('report').textContent=String(e);}
  finally{$('diagnose').disabled=false;}
};
$('samsung').onclick=()=>invoke('samsung_driver').catch(e=>$('report').textContent=String(e));
$('motion').checked=localStorage.getItem('studio.motion')!=='off';
function motion(){document.body.classList.toggle('still',!$('motion').checked);}
motion();
$('motion').onchange=()=>{motion();localStorage.setItem('studio.motion',$('motion').checked?'on':'off');};
$('remember').checked=localStorage.getItem('studio.remember')!=='off';
$('remember').onchange=()=>{localStorage.setItem('studio.remember',$('remember').checked?'on':'off');if (!$('remember').checked) localStorage.removeItem('studio.controls');syncControls();};
function loadControls(trim,cut){
  $('trim').value=Number.isFinite(trim)?Math.max(-24,Math.min(24,trim)):0;
  document.querySelectorAll('[name=cut]').forEach(r=>r.checked=Number(r.value)===([0,80,120].includes(cut)?cut:0));
}
if ($('remember').checked) {
  try {loadControls(...JSON.parse(localStorage.getItem('studio.controls')||'[0,0]'));} catch {loadControls(0,0);}
}
$('reset').onclick=()=>{loadControls(0,0);muted=false;syncControls();};
syncControls();
tick();
