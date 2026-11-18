// Generated WebAssembly loader; all application behavior lives in Rust.
import init from './ai_free_vpn_ui.js';
try {
  await init();
} catch (error) {
  document.body.textContent = 'OpenGodAI FreeVPN 界面载入失败，请重新打开应用。';
  console.error('OpenGodAI FreeVPN interface initialization failed:', error);
}
