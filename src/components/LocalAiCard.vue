<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Check, Copy, ExternalLink, LogIn, RefreshCw, Loader2, FlaskConical } from 'lucide-vue-next'
import { EFFORT_INFO, PROVIDER_INFO, useLocalAiStore } from '../stores/localAi'

const props = defineProps({
  provider: { type: String, required: true }, // 'claude' | 'codex'
  active:   { type: Boolean, default: false },
})
const emit = defineEmits(['select'])

const store = useLocalAiStore()
const info = computed(() => PROVIDER_INFO[props.provider])
const s = computed(() => store.state[props.provider])
const status = computed(() => s.value.status)
const ready = computed(() => store.isReady(props.provider))

// 실제로 실행되는 공식 프로그램 (이 앱이 만들거나 배포하는 것이 아니다)
const PROGRAM = {
  claude: { name: 'Claude Code', maker: 'Anthropic', account: 'Claude', plan: 'Claude 유료 구독(Pro · Max 등)' },
  codex:  { name: 'Codex CLI',   maker: 'OpenAI',    account: 'ChatGPT', plan: 'ChatGPT 유료 구독(Plus · Pro 등)' },
}
const program = computed(() => PROGRAM[props.provider])

const INSTALL_POLL_MS = 4000
let installPoll = null

onMounted(async () => {
  await store.loadSelection(props.provider)
  await store.loadGuide(props.provider)
  await store.refresh(props.provider)
  await store.loadCatalog(props.provider)

  // 선생님이 설치를 마치면 저절로 알아채도록, 설치 전일 때만 가볍게 살핀다
  installPoll = setInterval(() => {
    if (!status.value?.installed && s.value.phase !== 'login') {
      store.refresh(props.provider, { silent: true })
    }
  }, INSTALL_POLL_MS)
})

onBeforeUnmount(() => {
  clearInterval(installPoll)
  clearTimeout(flashTimer)
  clearTimeout(copyTimer)
})

// 연결이 끝나면 그 계정이 쓸 수 있는 모델 목록을 다시 받는다
watch(ready, (now, before) => {
  if (now && !before) store.loadCatalog(props.provider)
})

// ── 설치 안내 ────────────────────────────────────────────
const guide = computed(() => s.value.guide)
const showGuide = ref(false)
const guideVisible = computed(() =>
    s.value.phase !== 'login' && s.value.phase !== 'unknown' && (!status.value?.installed || showGuide.value))

// 운영체제에 따라 여는 창과 붙여 넣는 방법이 다르다
const guideSteps = computed(() => {
  const win = (guide.value?.os ?? 'windows') === 'windows'
  const shell = win ? 'PowerShell' : '터미널'
  return [
    {
      text: win
          ? '키보드의 Windows 키를 누르고 powershell 이라고 입력한 뒤, 목록에 나오는 「Windows PowerShell」을 엽니다. 관리자 권한은 필요 없습니다.'
          : '⌘ + Space를 눌러 Spotlight를 열고 「터미널」을 입력해 엽니다.',
    },
    {
      text: win
          ? '아래 명령을 복사해 PowerShell 창에 붙여 넣고 Enter를 누릅니다. 창 안에서 마우스 오른쪽 버튼을 누르면 붙여 넣어집니다.'
          : '아래 명령을 복사해 터미널 창에 붙여 넣고(⌘ + V) Enter를 누릅니다.',
      command: true,
    },
    { text: `글자가 올라가다 멈추고 설치가 끝났다는 안내가 나올 때까지 기다립니다. 보통 1~3분 걸립니다. 끝나면 ${shell} 창은 닫아도 됩니다.` },
    { text: '위의 「프로그램」 표시가 저절로 「설치됨」으로 바뀝니다. 1분이 지나도 그대로면 아래 [다시 확인]을 누르세요.' },
    { text: `[로그인하기] 단추가 나타나면 눌러서, 브라우저에서 ${program.value.account} 계정으로 로그인합니다.` },
  ]
})

const copied = ref(false)
let copyTimer = null

async function copyCommand() {
  if (!guide.value) return
  try {
    await navigator.clipboard.writeText(guide.value.command)
    copied.value = true
    clearTimeout(copyTimer)
    copyTimer = setTimeout(() => { copied.value = false }, 1800)
  } catch (e) {
    s.value.error = `복사하지 못했습니다. 명령을 직접 드래그해 복사해 주세요. (${e})`
  }
}

// 로그인이 끝나면 곧바로 이 방식을 쓰도록 바꾼다
async function connect() {
  await store.connect(props.provider)
  if (store.isReady(props.provider) && !props.active) emit('select')
}

// ── 모델 · 노력 ──────────────────────────────────────────
const models = computed(() => s.value.catalog?.models ?? [])
const isCustomModel = computed(() => !models.value.some(m => m.id === s.value.model))
const customModel = ref('')
const savedFlash = ref(false)
let flashTimer = null

function flashSaved() {
  savedFlash.value = true
  clearTimeout(flashTimer)
  flashTimer = setTimeout(() => { savedFlash.value = false }, 1500)
}

async function pickModel(id) {
  await store.setModel(props.provider, id)
  flashSaved()
}

async function applyCustomModel() {
  const id = customModel.value.trim()
  if (!id) return
  await store.setModel(props.provider, id)
  customModel.value = ''
  flashSaved()
}

const efforts = computed(() => ['default', ...store.effortsFor(props.provider)])
const effortHint = computed(() => EFFORT_INFO[s.value.effort]?.hint ?? '')

async function pickEffort(e) {
  await store.setEffort(props.provider, e)
  flashSaved()
}

const testSummary = computed(() => {
  const t = s.value.test
  if (!t) return ''
  const sec = (t.elapsed_ms / 1000).toFixed(1)
  return t.korean_ok
      ? `한글 정상 · ${sec}초 · ${t.model}`
      : `응답은 왔지만 문장이 다릅니다 · ${sec}초 · ${t.model}`
})
</script>

<template>
  <section class="lai" :class="{ 'lai--active': active }">
    <!-- 머리 -->
    <header class="lai-head">
      <span class="lai-mark" :class="`lai-mark--${provider}`">{{ info.mark }}</span>
      <div class="lai-title">
        <span class="lai-name">{{ info.name }}</span>
        <span class="lai-tagline">{{ info.tagline }}</span>
      </div>
      <button class="lai-use" :class="{ 'lai-use--on': active }" @click="emit('select')">
        <Check v-if="active" :size="13"/>
        {{ active ? '사용 중' : '이 방식 사용' }}
      </button>
    </header>

    <!-- 연결 상태: 프로그램 → 로그인 -->
    <ol class="lai-steps">
      <li class="lai-step" :class="{ 'lai-step--ok': status?.installed }">
        <span class="lai-step-dot"><Check v-if="status?.installed" :size="11"/><template v-else>1</template></span>
        <span class="lai-step-text">
          <b>프로그램</b>
          <span v-if="s.phase === 'unknown' || s.phase === 'checking' && !status">확인 중…</span>
          <span v-else-if="status?.installed">설치됨{{ status.version ? ` · v${status.version}` : '' }}</span>
          <span v-else>아직 없음</span>
        </span>
      </li>
      <li class="lai-step" :class="{ 'lai-step--ok': status?.logged_in }">
        <span class="lai-step-dot"><Check v-if="status?.logged_in" :size="11"/><template v-else>2</template></span>
        <span class="lai-step-text">
          <b>로그인</b>
          <span v-if="status?.logged_in" :title="status.account || ''">{{ status.account || '완료' }}{{ status.detail ? ` · ${status.detail}` : '' }}</span>
          <span v-else>필요</span>
        </span>
      </li>
    </ol>

    <!-- 로그인 대기 -->
    <div v-if="s.phase === 'login'" class="lai-box">
      <p class="lai-box-title"><Loader2 :size="15" class="lai-spin"/> 로그인을 기다리는 중…</p>
      <p class="lai-box-text">
        브라우저가 열리면 {{ program.account }} 계정으로 로그인해 주세요.
        함께 뜬 검은 창은 로그인이 끝나면 저절로 닫힙니다. 브라우저가 열리지 않으면 그 창에 나온 주소를 여세요.
      </p>
      <button class="lai-link" @click="store.cancelLogin(provider)">기다리기 그만두기</button>
    </div>

    <!-- 설치 전 -->
    <p v-else-if="!status?.installed && active && s.phase !== 'unknown'" class="lai-warn">
      아직 {{ program.name }}가 설치되지 않아 AI 기능을 쓸 수 없습니다. 아래 순서대로 설치해 주세요.
    </p>

    <!-- 설치됨, 로그인 전 -->
    <div v-else-if="status?.installed && !ready" class="lai-connect">
      <button class="lai-connect-btn" :disabled="s.phase === 'checking'" @click="connect">
        <LogIn :size="17"/> 로그인하기
      </button>
      <p v-if="active" class="lai-warn">아직 로그인하지 않아 AI 기능을 쓸 수 없습니다. 위 단추를 눌러 주세요.</p>
      <p class="lai-connect-hint">브라우저가 열리면 {{ program.account }} 계정으로 로그인만 하면 됩니다.</p>
    </div>

    <!-- 설치 방법 안내: 이 앱은 프로그램을 내려받거나 설치하지 않는다 -->
    <div v-if="guideVisible" class="lai-guide">
      <p class="lai-guide-title">{{ program.name }} 설치 방법</p>
      <p class="lai-guide-lead">
        {{ program.name }}는 {{ program.maker }}가 배포하는 공식 프로그램입니다.
        생기부ON이 대신 설치하지 않으므로, 아래 순서대로 한 번만 직접 설치해 주세요.
      </p>
      <ol class="lai-guide-steps">
        <li v-for="(step, i) in guideSteps" :key="i" class="lai-guide-step">
          <span class="lai-guide-num">{{ i + 1 }}</span>
          <div class="lai-guide-body">
            <span>{{ step.text }}</span>
            <div v-if="step.command && guide" class="lai-cmd">
              <code class="lai-cmd-text">{{ guide.command }}</code>
              <button class="lai-cmd-copy" @click="copyCommand">
                <Check v-if="copied" :size="13"/><Copy v-else :size="13"/>
                {{ copied ? '복사됨' : '복사' }}
              </button>
            </div>
          </div>
        </li>
      </ol>
      <ul class="lai-guide-notes">
        <li>{{ program.plan }}이 있어야 쓸 수 있습니다.</li>
        <li>설치했는데도 「설치됨」으로 바뀌지 않으면 생기부ON을 껐다 켠 뒤 다시 확인해 주세요.</li>
        <li>학교 PC의 보안 프로그램이 설치를 막으면 정보 담당 선생님께 문의하거나 OpenRouter 방식을 쓰세요.</li>
      </ul>
      <div class="lai-guide-actions">
        <button class="lai-guide-btn" @click="store.refresh(provider)">
          <RefreshCw :size="13" :class="{ 'lai-spin': s.phase === 'checking' }"/> 다시 확인
        </button>
        <button class="lai-guide-btn" @click="store.openGuidePage(provider)">
          <ExternalLink :size="13"/> 공식 설치 안내 열기
        </button>
      </div>
    </div>

    <!-- 연결됨: 모델 · 노력 -->
    <template v-if="ready && s.phase !== 'login'">
      <div class="lai-group">
        <div class="lai-group-head">
          <span class="lai-group-title">모델</span>
          <span v-if="savedFlash" class="lai-saved"><Check :size="12"/> 저장됨</span>
        </div>
        <div class="lai-models">
          <button
              v-for="m in models"
              :key="m.id"
              class="lai-model"
              :class="{ 'lai-model--on': s.model === m.id }"
              @click="pickModel(m.id)"
          >
            <span class="lai-radio"/>
            <span class="lai-model-text">
              <span class="lai-model-name">{{ m.label }}</span>
              <span v-if="m.description" class="lai-model-desc">{{ m.description }}</span>
            </span>
          </button>
          <div v-if="isCustomModel" class="lai-model lai-model--on lai-model--static">
            <span class="lai-radio"/>
            <span class="lai-model-text">
              <span class="lai-model-name">{{ s.model }}</span>
              <span class="lai-model-desc">직접 입력한 모델</span>
            </span>
          </div>
        </div>
        <div class="lai-custom">
          <input
              v-model="customModel"
              class="lai-custom-input"
              placeholder="다른 모델 이름 직접 입력"
              spellcheck="false"
              @keydown.enter="applyCustomModel"
          />
          <button class="lai-custom-btn" :disabled="!customModel.trim()" @click="applyCustomModel">적용</button>
        </div>
      </div>

      <div class="lai-group">
        <div class="lai-group-head">
          <span class="lai-group-title">생각하는 깊이</span>
        </div>
        <div class="lai-efforts">
          <button
              v-for="e in efforts"
              :key="e"
              class="lai-effort"
              :class="{ 'lai-effort--on': s.effort === e }"
              @click="pickEffort(e)"
          >{{ EFFORT_INFO[e]?.label ?? e }}</button>
        </div>
        <p class="lai-effort-hint">{{ effortHint }}</p>
      </div>

      <div class="lai-test">
        <button class="lai-test-btn" :disabled="s.testing" @click="store.test(provider)">
          <Loader2 v-if="s.testing" :size="14" class="lai-spin"/>
          <FlaskConical v-else :size="14"/>
          {{ s.testing ? '물어보는 중…' : '연결 테스트' }}
        </button>
        <span v-if="s.test" class="lai-test-result" :class="{ 'lai-test-result--warn': !s.test.korean_ok }">
          <Check v-if="s.test.korean_ok" :size="13"/> {{ testSummary }}
        </span>
      </div>
      <p v-if="s.testError" class="lai-error">{{ s.testError }}</p>
    </template>

    <p v-if="s.error" class="lai-error">{{ s.error }}</p>

    <!-- 관리 -->
    <footer v-if="status?.installed && s.phase !== 'login'" class="lai-foot">
      <button class="lai-link" @click="store.refresh(provider)"><RefreshCw :size="12"/> 상태 새로 고침</button>
      <button class="lai-link" @click="showGuide = !showGuide">{{ showGuide ? '설치 방법 닫기' : '설치 방법 보기' }}</button>
      <button v-if="status?.logged_in" class="lai-link" @click="store.logout(provider)">로그아웃</button>
    </footer>
  </section>
</template>

<style scoped>
.lai {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 22px;
  background-color: var(--bg-2);
  border: 1px solid var(--bd-1);
  border-radius: 14px;
  min-width: 0;
  transition: border-color 0.15s, box-shadow 0.15s;
}

.lai--active {
  border-color: var(--accent-hex);
  box-shadow: 0 0 0 3px rgba(var(--accent-rgb), 0.14);
}

/* 머리 */
.lai-head {
  display: flex;
  align-items: center;
  gap: 12px;
}

.lai-mark {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  flex-shrink: 0;
  border-radius: 11px;
  font-size: 16px;
  font-weight: 800;
  color: #fff;
}

.lai-mark--claude { background-color: #c96442; }
.lai-mark--codex  { background-color: #10a37f; }

.lai-title {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
  min-width: 0;
}

.lai-name { font-size: 16px; font-weight: 700; color: var(--tx-1); }
.lai-tagline { font-size: 12.5px; color: var(--tx-4); }

.lai-use {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-shrink: 0;
  padding: 7px 12px;
  border: 1px solid var(--bd-2);
  border-radius: 999px;
  background: none;
  color: var(--tx-3);
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 0.15s, color 0.15s, border-color 0.15s;
}

.lai-use:hover { background-color: var(--bg-hover); color: var(--tx-1); }

.lai-use--on {
  border-color: var(--accent-hex);
  background-color: var(--accent-hex);
  color: #fff;
}

.lai-use--on:hover { background-color: var(--accent-hex); color: #fff; }

/* 연결 상태 */
.lai-steps {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.lai-step {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 10px 12px;
  border-radius: 10px;
  background-color: var(--bg-1);
  border: 1px solid var(--bd-1);
  min-width: 0;
}

.lai-step-dot {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  flex-shrink: 0;
  border-radius: 50%;
  background-color: var(--bg-hover);
  color: var(--tx-4);
  font-size: 11px;
  font-weight: 700;
}

.lai-step--ok .lai-step-dot { background-color: var(--clr-green-text); color: #fff; }

.lai-step-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
  font-size: 12px;
  color: var(--tx-4);
}

.lai-step-text b { font-size: 12.5px; font-weight: 600; color: var(--tx-2); }
.lai-step-text span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

/* 진행 · 대기 상자 */
.lai-box {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px 16px;
  border-radius: 10px;
  background-color: rgba(var(--accent-rgb), 0.08);
}

.lai-box-title {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 0;
  font-size: 14px;
  font-weight: 600;
  color: var(--tx-1);
}

.lai-box-text { margin: 0; font-size: 12.5px; line-height: 1.6; color: var(--tx-3); }

.lai-spin { animation: lai-spin 0.9s linear infinite; }

@keyframes lai-spin { to { transform: rotate(360deg); } }

/* 연결하기 */
.lai-connect { display: flex; flex-direction: column; gap: 10px; }

.lai-connect-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 9px;
  width: 100%;
  padding: 14px;
  border: none;
  border-radius: 12px;
  background-color: var(--accent-hex);
  color: #fff;
  font-size: 15.5px;
  font-weight: 700;
  cursor: pointer;
  transition: background-color 0.15s;
}

.lai-connect-btn:hover:not(:disabled) { background-color: var(--accent-hex-hover); }
.lai-connect-btn:disabled { opacity: 0.5; cursor: not-allowed; }

.lai-warn {
  margin: 0;
  padding: 9px 12px;
  border-radius: 8px;
  background-color: var(--clr-warn-bg);
  color: var(--clr-warn-text);
  font-size: 12.5px;
  line-height: 1.5;
}

.lai-connect-hint { margin: 0; font-size: 12.5px; line-height: 1.6; color: var(--tx-4); text-align: center; }

/* 설치 방법 안내 */
.lai-guide {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
  border-radius: 12px;
  background-color: var(--bg-1);
  border: 1px solid var(--bd-1);
}

.lai-guide-title { margin: 0; font-size: 14px; font-weight: 700; color: var(--tx-1); }
.lai-guide-lead { margin: 0; font-size: 12.5px; line-height: 1.6; color: var(--tx-3); }

.lai-guide-steps {
  display: flex;
  flex-direction: column;
  gap: 11px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.lai-guide-step { display: flex; gap: 10px; }

.lai-guide-num {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  flex-shrink: 0;
  margin-top: 1px;
  border-radius: 50%;
  background-color: var(--accent-hex);
  color: #fff;
  font-size: 11px;
  font-weight: 700;
}

.lai-guide-body {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--tx-2);
}

.lai-cmd {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px;
  border-radius: 8px;
  background-color: var(--bg-2);
  border: 1px solid var(--bd-2);
}

.lai-cmd-text {
  font-family: var(--font-mono, ui-monospace, Consolas, monospace);
  font-size: 12px;
  line-height: 1.5;
  color: var(--tx-1);
  word-break: break-all;
  user-select: all;
}

.lai-cmd-copy {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  align-self: flex-start;
  padding: 6px 12px;
  border: none;
  border-radius: 7px;
  background-color: var(--accent-hex);
  color: #fff;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
}

.lai-cmd-copy:hover { background-color: var(--accent-hex-hover); }

.lai-guide-notes {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin: 0;
  padding: 10px 0 0 16px;
  border-top: 1px solid var(--bd-1);
  list-style: disc;
  font-size: 12px;
  line-height: 1.55;
  color: var(--tx-4);
}

.lai-guide-actions { display: flex; flex-wrap: wrap; gap: 8px; }

.lai-guide-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border: 1px solid var(--bd-2);
  border-radius: 8px;
  background: none;
  color: var(--tx-2);
  font-size: 12.5px;
  cursor: pointer;
}

.lai-guide-btn:hover { background-color: var(--bg-hover); }

/* 모델 · 노력 */
.lai-group { display: flex; flex-direction: column; gap: 8px; }

.lai-group-head { display: flex; align-items: center; justify-content: space-between; min-height: 18px; }
.lai-group-title { font-size: 12.5px; font-weight: 700; color: var(--tx-3); letter-spacing: 0.02em; }

.lai-saved {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 12px;
  color: var(--clr-green-text);
}

.lai-models {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 348px;
  overflow-y: auto;
  scrollbar-width: thin;
}

.lai-model {
  display: flex;
  align-items: center;
  gap: 11px;
  width: 100%;
  padding: 9px 12px;
  border: 1px solid var(--bd-1);
  border-radius: 10px;
  background-color: var(--bg-1);
  text-align: left;
  cursor: pointer;
  transition: border-color 0.12s, background-color 0.12s;
}

.lai-model:hover { border-color: var(--bd-2); }
.lai-model--static { cursor: default; }

.lai-model--on {
  border-color: var(--accent-hex);
  background-color: rgba(var(--accent-rgb), 0.08);
}

.lai-radio {
  width: 15px;
  height: 15px;
  flex-shrink: 0;
  border: 2px solid var(--bd-2);
  border-radius: 50%;
  box-sizing: border-box;
}

.lai-model--on .lai-radio {
  border: 4.5px solid var(--accent-hex);
}

.lai-model-text { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
.lai-model-name { font-size: 13.5px; font-weight: 600; color: var(--tx-1); }
.lai-model-desc {
  font-size: 12px;
  color: var(--tx-4);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.lai-custom { display: flex; gap: 6px; }

.lai-custom-input {
  flex: 1;
  min-width: 0;
  padding: 7px 10px;
  border: 1px solid var(--bd-1);
  border-radius: 8px;
  background-color: var(--bg-1);
  color: var(--tx-1);
  font-size: 12.5px;
  font-family: ui-monospace, Consolas, monospace;
}

.lai-custom-input:focus { outline: none; border-color: var(--accent-hex); }
.lai-custom-input::placeholder { font-family: inherit; color: var(--tx-4); }

.lai-custom-btn {
  padding: 7px 12px;
  border: 1px solid var(--bd-2);
  border-radius: 8px;
  background: none;
  color: var(--tx-2);
  font-size: 12.5px;
  cursor: pointer;
}

.lai-custom-btn:disabled { opacity: 0.4; cursor: not-allowed; }

.lai-efforts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(46px, 1fr));
  gap: 2px;
  padding: 3px;
  border-radius: 10px;
  background-color: var(--bg-1);
  border: 1px solid var(--bd-1);
}

.lai-effort {
  min-width: 0;
  padding: 7px 2px;
  border: none;
  border-radius: 7px;
  background: none;
  color: var(--tx-3);
  font-size: 12.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition: background-color 0.12s, color 0.12s;
}

.lai-effort:hover { color: var(--tx-1); }

.lai-effort--on {
  background-color: var(--accent-hex);
  color: #fff;
}

.lai-effort--on:hover { color: #fff; }

.lai-effort-hint { margin: 0; font-size: 12.5px; color: var(--tx-4); min-height: 18px; }

/* 테스트 */
.lai-test { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }

.lai-test-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 13px;
  border: 1px solid var(--bd-2);
  border-radius: 8px;
  background: none;
  color: var(--tx-2);
  font-size: 13px;
  cursor: pointer;
}

.lai-test-btn:hover:not(:disabled) { background-color: var(--bg-hover); }
.lai-test-btn:disabled { opacity: 0.6; cursor: wait; }

.lai-test-result {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 12.5px;
  color: var(--clr-green-text);
}

.lai-test-result--warn { color: var(--clr-warn-text); }

.lai-error {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.55;
  color: var(--clr-red-text);
  word-break: break-word;
}

/* 관리 링크 */
.lai-foot {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 14px;
  padding-top: 12px;
  border-top: 1px solid var(--bd-1);
}

.lai-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: none;
  background: none;
  color: var(--tx-4);
  font-size: 12px;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 2px;
}

.lai-link:hover { color: var(--tx-2); }
</style>
