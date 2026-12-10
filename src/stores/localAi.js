import { acceptHMRUpdate, defineStore } from 'pinia'
import { reactive, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'

// 연결 방식: OpenRouter(API 키) 또는 내 컴퓨터의 Claude · ChatGPT(구독 로그인)
export const PROVIDERS = ['openrouter', 'claude', 'codex']
export const LOCAL_PROVIDERS = ['claude', 'codex']

export const PROVIDER_INFO = {
  openrouter: { name: 'OpenRouter', tagline: 'API 키 · 종량제', mark: 'OR' },
  claude:     { name: 'Claude',     tagline: 'Claude Code 사용', mark: 'C' },
  codex:      { name: 'ChatGPT',    tagline: 'Codex CLI 사용', mark: 'G' },
}

// 노력 수준 표시 이름과 설명 (CLI가 쓰는 값 → 화면 문구)
export const EFFORT_INFO = {
  default: { label: '자동',    hint: '모델이 정한 기본 깊이로 생각합니다.' },
  minimal: { label: '최소',    hint: '거의 생각하지 않고 바로 답합니다. 가장 빠릅니다.' },
  low:     { label: '빠르게',  hint: '짧게 생각하고 빨리 답합니다. 사용량이 가장 적습니다.' },
  medium:  { label: '보통',    hint: '대부분의 생기부 문장에 알맞은 균형입니다.' },
  high:    { label: '깊게',    hint: '더 오래 생각해 문장을 다듬습니다. 시간이 더 걸립니다.' },
  xhigh:   { label: '더 깊게', hint: '여러 번 따져 보며 씁니다. 느리고 사용량이 많습니다.' },
  max:     { label: '최대',    hint: '가장 깊이 생각합니다. 매우 느리고 사용량이 큽니다.' },
  ultra:   { label: '최고',    hint: '모델이 낼 수 있는 가장 깊은 수준입니다.' },
}

const LOGIN_POLL_MS = 2500
const LOGIN_TIMEOUT_MS = 10 * 60 * 1000

function emptyState() {
  return {
    // 'unknown' | 'checking' | 'idle' | 'login' | 'error'
    phase: 'unknown',
    status: null,          // { installed, version, logged_in, account, detail }
    guide: null,           // { os, command, page_url } — 공식 설치 명령과 안내 페이지
    error: '',
    catalog: null,         // { models, efforts, live }
    model: 'default',
    effort: 'default',
    testing: false,
    test: null,            // { text, model, elapsed_ms, korean_ok }
    testError: '',
  }
}

export const useLocalAiStore = defineStore('localAi', () => {
  const provider = ref('openrouter')
  const providerLoaded = ref(false)
  const state = reactive({ claude: emptyState(), codex: emptyState() })

  // 로그인 대기 취소용 (provider → 세대 번호)
  const loginRun = { claude: 0, codex: 0 }

  // ── 연결 방식 ────────────────────────────────────────────
  async function loadProvider() {
    const v = await invoke('get_global_config', { key: 'ai_provider' })
    provider.value = PROVIDERS.includes(v) ? v : 'openrouter'
    providerLoaded.value = true
    return provider.value
  }

  async function setProvider(value) {
    if (!PROVIDERS.includes(value)) throw new Error(`알 수 없는 연결 방식: ${value}`)
    await invoke('set_global_config', { key: 'ai_provider', value })
    provider.value = value
  }

  // ── 상태 ────────────────────────────────────────────────
  function isReady(p) {
    const st = state[p]?.status
    return !!(st?.installed && st?.logged_in)
  }

  // silent: 설치가 끝났는지 주기적으로 살필 때 — 화면을 '확인 중'으로 깜빡이지 않는다
  async function refresh(p, { silent = false } = {}) {
    const s = state[p]
    if (s.phase === 'login') return s.status
    if (!silent) s.phase = 'checking'
    try {
      s.status = await invoke('local_ai_status', { provider: p })
      if (!silent || s.phase === 'unknown') s.phase = 'idle'
      if (!silent) s.error = ''
    } catch (e) {
      if (!silent) {
        s.phase = 'error'
        s.error = String(e)
      }
    }
    return s.status
  }

  // ── 설치 안내 ────────────────────────────────────────────
  // 이 앱은 프로그램을 내려받거나 설치하지 않는다. 공식 설치 방법을 보여 주기만 한다.
  async function loadGuide(p) {
    const s = state[p]
    if (s.guide) return s.guide
    try {
      s.guide = await invoke('local_ai_install_guide', { provider: p })
    } catch (e) {
      s.error = String(e)
    }
    return s.guide
  }

  async function openGuidePage(p) {
    const guide = await loadGuide(p)
    if (!guide) return
    try {
      await openUrl(guide.page_url)
    } catch (e) {
      state[p].error = `안내 페이지를 열 수 없습니다: ${e}`
    }
  }

  async function loadSelection(p) {
    const s = state[p]
    const [model, effort] = await Promise.all([
      invoke('get_global_config', { key: `${p}_cli_model` }),
      invoke('get_global_config', { key: `${p}_cli_effort` }),
    ])
    s.model = model || 'default'
    s.effort = effort || 'default'
  }

  async function loadCatalog(p) {
    const s = state[p]
    try {
      s.catalog = await invoke('local_ai_models', { provider: p })
    } catch (e) {
      s.error = String(e)
    }
  }

  async function setModel(p, model) {
    const value = (model || 'default').trim() || 'default'
    await invoke('set_global_config', { key: `${p}_cli_model`, value })
    state[p].model = value
    // 모델이 바뀌면 지원하지 않는 노력 수준은 자동으로 되돌린다
    const allowed = effortsFor(p)
    if (state[p].effort !== 'default' && !allowed.includes(state[p].effort)) {
      await setEffort(p, 'default')
    }
  }

  async function setEffort(p, effort) {
    const value = effort || 'default'
    await invoke('set_global_config', { key: `${p}_cli_effort`, value })
    state[p].effort = value
  }

  // 지금 고른 모델이 지원하는 노력 수준 (모델이 밝히지 않으면 공통 목록)
  function effortsFor(p) {
    const s = state[p]
    const found = s.catalog?.models?.find(m => m.id === s.model)
    const list = found?.efforts?.length ? found.efforts : (s.catalog?.efforts ?? [])
    return list
  }

  // ── 로그인 ───────────────────────────────────────────────
  // 설치는 선생님이 직접 한다. 설치된 프로그램의 공식 로그인 창을 열고 끝나기를 기다린다.
  async function connect(p) {
    const s = state[p]
    if (s.phase === 'login') return
    s.error = ''
    try {
      const st = await invoke('local_ai_status', { provider: p })
      s.status = st
      if (!st.installed) {
        s.phase = 'idle'
        return
      }
      if (!st.logged_in) {
        await login(p)
      } else {
        s.phase = 'idle'
      }
      if (isReady(p)) await loadCatalog(p)
    } catch (e) {
      s.phase = 'error'
      s.error = String(e)
    }
  }

  async function login(p) {
    const s = state[p]
    s.phase = 'login'
    s.error = ''
    const run = ++loginRun[p]
    await invoke('local_ai_login', { provider: p })

    const started = Date.now()
    while (loginRun[p] === run && Date.now() - started < LOGIN_TIMEOUT_MS) {
      await new Promise(r => setTimeout(r, LOGIN_POLL_MS))
      if (loginRun[p] !== run) return
      const st = await invoke('local_ai_status', { provider: p })
      s.status = st
      if (st.logged_in) {
        s.phase = 'idle'
        return
      }
    }
    if (loginRun[p] === run) {
      s.phase = 'error'
      s.error = '로그인을 기다리다 시간이 지났습니다. 다시 [로그인하기]를 눌러 주세요.'
    }
  }

  function cancelLogin(p) {
    loginRun[p]++
    if (state[p].phase === 'login') state[p].phase = 'idle'
  }

  async function logout(p) {
    const s = state[p]
    s.error = ''
    try {
      s.status = await invoke('local_ai_logout', { provider: p })
      s.test = null
    } catch (e) {
      s.error = String(e)
    }
  }

  // 한글이 깨지지 않고 오가는지 실제로 한 번 물어본다
  async function test(p) {
    const s = state[p]
    s.testing = true
    s.test = null
    s.testError = ''
    try {
      s.test = await invoke('local_ai_test', {
        provider: p,
        model: s.model === 'default' ? null : s.model,
        effort: s.effort === 'default' ? null : s.effort,
      })
    } catch (e) {
      s.testError = String(e)
    } finally {
      s.testing = false
    }
  }

  // AI 생성 창 등에서 쓰는 한 줄 요약
  async function describeActive() {
    const p = providerLoaded.value ? provider.value : await loadProvider()
    if (p === 'openrouter') return { provider: p, name: PROVIDER_INFO[p].name, model: null }
    await loadSelection(p)
    return { provider: p, name: PROVIDER_INFO[p].name, model: state[p].model }
  }

  return {
    provider, providerLoaded, state,
    loadProvider, setProvider,
    isReady, refresh, loadSelection, loadCatalog, setModel, setEffort, effortsFor,
    loadGuide, openGuidePage,
    connect, login, cancelLogin, logout, test, describeActive,
  }
})

if (import.meta.hot) import.meta.hot.accept(acceptHMRUpdate(useLocalAiStore, import.meta.hot))
