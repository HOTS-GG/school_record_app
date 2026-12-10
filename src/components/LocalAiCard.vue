<script setup>
import { computed, onMounted, ref, watch } from 'vue'
import { Check, Download, LogIn, RefreshCw, Loader2, FlaskConical } from 'lucide-vue-next'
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

const DOWNLOAD_HINT = {
  claude: '처음 한 번, 약 300MB를 내려받아 설치합니다.',
  codex:  '처음 한 번, 약 130MB를 내려받아 설치합니다.',
}

onMounted(async () => {
  await store.loadSelection(props.provider)
  await store.refresh(props.provider)
  await store.loadCatalog(props.provider)
})

// 연결이 끝나면 그 계정이 쓸 수 있는 모델 목록을 다시 받는다
watch(ready, (now, before) => {
  if (now && !before) store.loadCatalog(props.provider)
})

// ── 진행 표시 ────────────────────────────────────────────
const percent = computed(() => {
  const p = s.value.progress
  return p?.total > 0 ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : 0
})

const progressLabel = computed(() => {
  const p = s.value.progress
  const mb = (n) => Math.round(n / 1024 / 1024)
  switch (p?.stage) {
    case 'downloading':
      return p.total > 0
          ? `내려받는 중… ${percent.value}% (${mb(p.downloaded)} / ${mb(p.total)} MB)`
          : `내려받는 중… ${mb(p.downloaded)} MB`
    case 'verifying':  return '내려받은 파일을 확인하는 중…'
    case 'installing': return '설치하는 중… 잠시만 기다려 주세요.'
    default:           return '최신 버전을 확인하는 중…'
  }
})

// 연결이 끝나면 곧바로 이 방식을 쓰도록 바꾼다 — 버튼 한 번으로 끝나야 한다
async function connect() {
  await store.connect(props.provider)
  if (store.isReady(props.provider) && !props.active) emit('select')
}

function reinstall() {
  store.install(props.provider).catch((e) => {
    s.value.error = String(e)
    s.value.phase = 'error'
  })
}

const connectLabel = computed(() => {
  if (!status.value?.installed) return '연결하기'
  return '로그인하기'
})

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

    <!-- 설치 진행 -->
    <div v-if="s.phase === 'installing'" class="lai-box">
      <div class="lai-bar">
        <div
            class="lai-bar-fill"
            :class="{ 'lai-bar-fill--pulse': s.progress?.stage !== 'downloading' || !s.progress?.total }"
            :style="{ width: (s.progress?.stage === 'downloading' && s.progress?.total) ? percent + '%' : '100%' }"
        />
      </div>
      <p class="lai-box-text">{{ progressLabel }}</p>
    </div>

    <!-- 로그인 대기 -->
    <div v-else-if="s.phase === 'login'" class="lai-box">
      <p class="lai-box-title"><Loader2 :size="15" class="lai-spin"/> 로그인을 기다리는 중…</p>
      <p class="lai-box-text">
        브라우저가 열리면 {{ info.name }} 계정으로 로그인해 주세요.
        함께 뜬 검은 창은 로그인이 끝나면 저절로 닫힙니다. 브라우저가 열리지 않으면 그 창에 나온 주소를 여세요.
      </p>
      <button class="lai-link" @click="store.cancelLogin(provider)">기다리기 그만두기</button>
    </div>

    <!-- 아직 연결 전 -->
    <div v-else-if="!ready" class="lai-connect">
      <button class="lai-connect-btn" :disabled="s.phase === 'checking'" @click="connect">
        <component :is="status?.installed ? LogIn : Download" :size="17"/>
        {{ connectLabel }}
      </button>
      <p v-if="active" class="lai-warn">아직 연결되지 않아 AI 기능을 쓸 수 없습니다. 위 버튼을 눌러 주세요.</p>
      <p class="lai-connect-hint">
        <template v-if="!status?.installed">{{ DOWNLOAD_HINT[provider] }} 그다음 브라우저에서 로그인만 하면 됩니다.</template>
        <template v-else>브라우저가 열리면 로그인만 하면 됩니다.</template>
      </p>
    </div>

    <!-- 연결됨: 모델 · 노력 -->
    <template v-else>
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
    <footer v-if="status?.installed && s.phase !== 'installing' && s.phase !== 'login'" class="lai-foot">
      <button class="lai-link" @click="store.refresh(provider)"><RefreshCw :size="12"/> 상태 새로 고침</button>
      <button class="lai-link" @click="reinstall">최신 버전으로 다시 설치</button>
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

.lai-bar { height: 8px; border-radius: 999px; background-color: var(--bg-hover); overflow: hidden; }

.lai-bar-fill {
  height: 100%;
  border-radius: 999px;
  background-color: var(--accent-hex);
  transition: width 0.25s;
}

.lai-bar-fill--pulse { animation: lai-pulse 1.2s ease-in-out infinite; }

@keyframes lai-pulse {
  0%, 100% { opacity: 0.4; }
  50% { opacity: 1; }
}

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
