'use strict';

class RazzeApiError extends Error {
  // data: os campos a mais do erro (ex.: o desafio do 2FA, o identificador da conta que já tem o e-mail)
  constructor(status, code, message, data = {}) { super(message); this.name = 'RazzeApiError'; this.status = status; this.code = code; this.data = data; }
}

class RazzeApiClient {
  constructor(baseUrl, options = {}) {
    let parsed;
    let raw = String(baseUrl || '').trim();
    // Digitado sem o protocolo ("api.seudominio.com" ou "127.0.0.1:8787"): HTTPS, ou HTTP no próprio PC
    if (raw && !/^[a-z][a-z0-9+.-]*:\/\//i.test(raw)) raw = (/^(localhost|127\.0\.0\.1)(:|\/|$)/i.test(raw) ? 'http://' : 'https://') + raw;
    try { parsed = new URL(raw); } catch { throw new Error('URL da RazzeAPI inválida.'); }
    if (parsed.protocol !== 'https:' && !(parsed.protocol === 'http:' && ['localhost', '127.0.0.1'].includes(parsed.hostname))) {
      throw new Error('A RazzeAPI deve usar HTTPS; HTTP só é aceito em localhost.');
    }
    if (parsed.username || parsed.password || parsed.search || parsed.hash) throw new Error('A URL da RazzeAPI não pode conter credenciais ou parâmetros.');
    this.baseUrl = parsed.origin.replace(/\/+$/, '');
    this.fetch = options.fetch || globalThis.fetch;
    this.timeoutMs = options.timeoutMs || 15_000;
    this.accessToken = '';
  }

  setAccessToken(token) { this.accessToken = typeof token === 'string' ? token : ''; }

  async request(method, endpoint, body) {
    const headers = { Accept: 'application/json' };
    if (this.accessToken) headers.Authorization = 'Bearer ' + this.accessToken;
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    let response;
    try {
      response = await this.fetch(this.baseUrl + endpoint, {
        method, headers, body: body === undefined ? undefined : JSON.stringify(body), redirect: 'error',
        signal: AbortSignal.timeout(this.timeoutMs),
      });
    } catch (error) {
      if (error?.name === 'TimeoutError') throw new RazzeApiError(0, 'timeout', 'O servidor da conta demorou para responder. Tente de novo.');
      throw new RazzeApiError(0, 'network_error', 'Não deu para falar com o servidor da conta. Confira a internet e tente de novo.');
    }
    let payload = {};
    try { payload = await response.json(); } catch {}
    if (!response.ok) {
      const error = payload && payload.error || {};
      // 5xx sem o JSON da RazzeAPI: quem respondeu foi o proxy (Caddy dá 502 quando a API caiu ou está reiniciando).
      // A API não recusou nada; dizer "recusou" fazia a pessoa achar que o erro era dela
      if (!error.code && !error.message && response.status >= 500) {
        throw new RazzeApiError(response.status, 'server_unavailable', 'O servidor da conta está fora do ar ou reiniciando. Tente de novo em alguns minutos.');
      }
      throw new RazzeApiError(response.status, error.code || 'request_failed', error.message || `O servidor da conta respondeu com erro (HTTP ${response.status}).`, error);
    }
    return payload;
  }

  heartbeat(body) { return this.request('POST', '/v1/presence/heartbeat', body); }
  offline() { return this.request('DELETE', '/v1/presence'); }
  listRooms() { return this.request('GET', '/v1/rooms'); }
  health() { return this.request('GET', '/v1/health'); }
  register(email, password, displayName, handleName) { return this.request('POST', '/v1/auth/register', { email, password, displayName, ...(handleName ? { handleName } : {}) }); }
  // login: e-mail ou identificador (nome#1234). Vai também como "email" para servidor antigo, que só conhece esse campo
  login(login, password) { return this.request('POST', '/v1/auth/login', { email: login, login, password }); }
  login2fa(challenge, code) { return this.request('POST', '/v1/auth/login/2fa', { challenge, code }); }
  confirmEmail(email, code) { return this.request('POST', '/v1/auth/confirm-email', { email, code }); }
  resendConfirmation(email) { return this.request('POST', '/v1/auth/confirm-email/resend', { email }); }
  forgot(login) { return this.request('POST', '/v1/auth/forgot', { login }); }
  forgotReset(body) { return this.request('POST', '/v1/auth/forgot/reset', body); }
  googleFinish(ticket, handleName) { return this.request('POST', '/v1/auth/google/finish', { ticket, handleName }); }
  setHandle(name) { return this.request('PATCH', '/v1/me/handle', { name }); }
  keepHandle() { return this.request('PATCH', '/v1/me/handle', { keep: true }); }
  changeEmail(body) { return this.request('POST', '/v1/me/email', body); }
  verifyEmail() { return this.request('POST', '/v1/me/email/verify'); }
  confirmEmailChange(code, purpose) { return this.request('POST', '/v1/me/email/confirm', { code, purpose }); }
  passwordSetup(body) { return this.request('POST', '/v1/me/password-setup', body); }
  twoFactorSetup(body) { return this.request('POST', '/v1/me/2fa/setup', body); }
  twoFactorEnable(code) { return this.request('POST', '/v1/me/2fa/enable', { code }); }
  twoFactorDisable(body) { return this.request('POST', '/v1/me/2fa/disable', body); }
  twoFactorRecovery(body) { return this.request('POST', '/v1/me/2fa/recovery', body); }
  logout() { return this.request('POST', '/v1/auth/logout'); }
  me() { return this.request('GET', '/v1/me'); }
  listFriends() { return this.request('GET', '/v1/friends'); }
  friendRequests() { return this.request('GET', '/v1/friends/requests'); }
  requestFriend(nickname) { return this.request('POST', '/v1/friends/requests', { nickname }); }
  requestFriendById(userId) { return this.request('POST', '/v1/friends/requests', { userId }); }
  acceptFriendRequest(id) { return this.request('POST', '/v1/friends/requests/' + encodeURIComponent(id) + '/accept'); }
  cancelFriendRequest(id) { return this.request('DELETE', '/v1/friends/requests/' + encodeURIComponent(id)); }
  removeFriend(id) { return this.request('DELETE', '/v1/friends/' + encodeURIComponent(id)); }
  googleConfig() { return this.request('GET', '/v1/auth/google/config'); }
  googleLogin(login) { return this.request('POST', '/v1/auth/google', login); }
  googleLink(body) { return this.request('POST', '/v1/me/google', body); }
  googleUnlink(body = {}) { return this.request('DELETE', '/v1/me/google', body); }
  changePassword(currentPassword, newPassword, code2fa) { return this.request('POST', '/v1/me/password', { currentPassword, newPassword, ...(code2fa ? { code2fa } : {}) }); }
  resetPassword(email, code, password) { return this.request('POST', '/v1/auth/reset', { email, code, password }); }
  setActivity(activity) { return this.request('PUT', '/v1/me/activity', activity); }
  setBio(bio) { return this.request('PATCH', '/v1/me', { bio }); }
  sendFeedback(feedback) { return this.request('POST', '/v1/feedback', feedback); }
  friendLinkCreate() { return this.request('POST', '/v1/friends/links'); }
  friendLinkList() { return this.request('GET', '/v1/friends/links'); }
  friendLinkRevoke(id) { return this.request('DELETE', '/v1/friends/links/' + encodeURIComponent(id)); }
  friendLinkPreview(token) { return this.request('GET', '/v1/friends/links/preview?token=' + encodeURIComponent(token)); }
  friendLinkAccept(token) { return this.request('POST', '/v1/friends/links/accept', { token }); }
  sendMessage(to, text) { return this.request('POST', '/v1/messages', { to, text }); }
  sendSignal(to, text, fromDevice) { return this.request('POST', '/v1/signals', { to, text, ...(fromDevice ? { fromDevice } : {}) }); }
  signals(device) { return this.request('GET', '/v1/signals' + (device ? '?device=' + encodeURIComponent(device) : '')); }
  setDmKey(publicKey) { return this.request('PUT', '/v1/me/dm-key', { publicKey }); }
  dmDevices() { return this.request('GET', '/v1/me/dm-devices'); }
  setDmDevice(id, device) { return this.request('PUT', '/v1/me/dm-devices/' + encodeURIComponent(id), device); }
  messages(after = 0) { return this.request('GET', '/v1/messages?after=' + Math.max(0, Math.floor(Number(after) || 0))); }
  listNetworks() { return this.request('GET', '/v1/networks'); }
  getNetwork(id) { return this.request('GET', '/v1/networks/' + encodeURIComponent(id)); }
  createNetwork(network) { return this.request('POST', '/v1/networks', network); }
  updateNetwork(id, patch) { return this.request('PATCH', '/v1/networks/' + encodeURIComponent(id), patch); }
  deleteNetwork(id) { return this.request('DELETE', '/v1/networks/' + encodeURIComponent(id)); }
  listMembers(id) { return this.request('GET', '/v1/networks/' + encodeURIComponent(id) + '/members'); }
  removeMember(id, userId) { return this.request('DELETE', '/v1/networks/' + encodeURIComponent(id) + '/members/' + encodeURIComponent(userId)); }
  listDevices(id) { return this.request('GET', '/v1/networks/' + encodeURIComponent(id) + '/devices'); }
  registerDevice(id, device) { return this.request('POST', '/v1/networks/' + encodeURIComponent(id) + '/devices', device); }
  updateDeviceEndpoint(id, deviceId, endpoint) { return this.request('PATCH', '/v1/networks/' + encodeURIComponent(id) + '/devices/' + encodeURIComponent(deviceId) + '/endpoint', endpoint); }
  removeDevice(id, deviceId) { return this.request('DELETE', '/v1/networks/' + encodeURIComponent(id) + '/devices/' + encodeURIComponent(deviceId)); }
  createInvite(id, options = {}) { return this.request('POST', '/v1/networks/' + encodeURIComponent(id) + '/invites', options); }
  acceptInvite(token) { return this.request('POST', '/v1/invites/accept', { token }); }
  // Painel de administração do app: só as rotas do painel (lista fechada), com a sessão da própria conta; o servidor
  // confere o papel de administrador em toda chamada. Nada de banco, rede nem cliente; código de senha só o de uso único (reset-code).
  admin(method, endpoint, body) {
    const rota = /^\/v1\/admin\/(?:analytics|overview|settings|allowlist|allowlist\/[^/?#\s]{3,254}|users|users\/[a-f0-9]{32}|users\/[a-f0-9]{32}\/(?:approve|revoke-sessions|reset-code|2fa-reset)|feedback|feedback\/[a-f0-9]{32}(?:\/imagem)?)$/;
    if (!['GET', 'POST', 'PATCH', 'DELETE'].includes(method) || typeof endpoint !== 'string' || !rota.test(endpoint)) throw new RazzeApiError(0, 'admin_route', 'Rota de administração não permitida.');
    if (body !== undefined && (body === null || typeof body !== 'object' || Array.isArray(body) || JSON.stringify(body).length > 2000)) throw new RazzeApiError(0, 'admin_body', 'Pedido de administração inválido.');
    return this.request(method, endpoint, body);
  }
}

module.exports = { RazzeApiClient, RazzeApiError };
