// Aplikace Apparel Studio otevírá ui/index.html. Její obrazovka je ale models/, mockupy tu
// nefungují (čtou ../contract/, které v aplikaci není). V prohlížeči tenhle soubor nedělá nic.
if (window.__TAURI__) location.replace('models/index.html')
