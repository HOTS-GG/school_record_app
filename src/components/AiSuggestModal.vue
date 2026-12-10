<script setup>
import { ref, computed, onMounted } from 'vue'
import { Sparkles, RefreshCw, Check, Eye, EyeOff, Brain, FileText, FileSearch } from 'lucide-vue-next'
import { useAiStore, AI_MODELS, DEFAULT_MODEL } from '../stores/ai'
import { useLocalAiStore } from '../stores/localAi'
import BaseModal from './BaseModal.vue'

const props = defineProps({
  activityId:      { type: Number, required: true },
  studentId:       { type: Number, required: true },
  activityName:    { type: String, required: true },
  studentName:     { type: String, required: true },
  areaName:        { type: String, required: true },
  areaId:          { type: Number, required: true },
  currentContent:  { type: String, default: '' },
  byteLimit:       { type: Number, default: null },
  studentBehavior: { type: Object, default: null },
  areaItems:       { type: Object, default: null }, // 영역별 항목 구조
})

const emit = defineEmits(['close', 'accept'])

const aiStore = useAiStore()
const localAi = useLocalAiStore()

const step = ref('loading') // 'loading' | 'api-key' | 'form' | 'generating' | 'result' | 'error' | 'blocked'
const apiKeyInput  = ref('')
const showKey      = ref(false)
const requirements = ref('')
const result       = ref('')
const errorMsg     = ref('')
const usedModel    = ref('')
const promptTokens     = ref(0)
const completionTokens = ref(0)
const totalTokens      = ref(0)
const selectedModelLabel = ref('')

// 행동 프로필 포함 여부
const includeBehavior = ref(true)

// 작성 바이트 수 슬라이더
const GEN_BYTES_MIN = 100
const GEN_BYTES_MAX = 2100
const GEN_BYTES_STEP = 50
const genBytes = ref(500)

// 실제 전송된 프롬프트 (결과 화면에서 확인용)
const sentSystemPrompt = ref('')
const sentUserMessage  = ref('')
const showPrompt       = ref(false)

// PDF 분석 자료 포함 여부
const includePdf = ref(true)
// 이 셀의 PDF 분석 노트 목록
const pdfNotesList = ref([])

// 행동 프로필 체크 요약 (ON일 때 뱃지로 표시)
const behaviorSummary = computed(() => {
  const b = props.studentBehavior
  if (!b) return null
  if (b.checks) {
    const count = Object.values(b.checks).filter(v => v?.checked).length
    return count > 0 ? `${count}개 항목` : null
  }
  return null
})

const hasBehavior = computed(() => !!props.studentBehavior && behaviorSummary.value !== null)

onMounted(async () => {
  // 연결 방식에 따라 준비 상태를 본다 — API 키는 OpenRouter를 쓸 때만 필요하다
  const active = await localAi.describeActive()
  if (active.provider === 'openrouter') {
    const modelValue = (await aiStore.getModel()) || DEFAULT_MODEL
    const found = AI_MODELS.find(m => m.value === modelValue)
    selectedModelLabel.value = found ? found.label : modelValue

    const key = await aiStore.getApiKey()
    step.value = key ? 'form' : 'api-key'
  } else {
    selectedModelLabel.value = `${active.name} · ${active.model === 'default' ? '기본 모델' : active.model}`
    step.value = 'form'
  }

  // 이 셀의 PDF 분석 노트 목록 조회
  try {
    pdfNotesList.value = await aiStore.getCellPdfNotes(props.activityId, props.studentId)
  } catch { pdfNotesList.value = [] }

  // 작성 바이트 수 초기값 (마지막 사용값 → 설정 기본값 → 영역 제한 → 500)
  try {
    const last = await aiStore.getLastGenBytes()
    const def = last ?? await aiStore.getDefaultGenBytes()
    genBytes.value = def ?? props.byteLimit ?? 500
  } catch { genBytes.value = props.byteLimit ?? 500 }
})

async function saveApiKey() {
  const key = apiKeyInput.value.trim()
  if (!key) return
  await aiStore.setApiKey(key)
  step.value = 'form'
}

// ── 미디어 생성 요청 차단 ──────────────────────────────────────
const MEDIA_KEYWORDS = [
  '이미지', '사진', '영상', '동영상', '그림', '삽화', '애니메이션',
  'image', 'photo', 'picture', 'video', 'gif', 'animation', 'draw', 'paint',
  '그려', '찍어', '촬영',
]

function isMediaRequest(text) {
  if (!text) return false
  const lower = text.toLowerCase()
  return MEDIA_KEYWORDS.some(kw => lower.includes(kw.toLowerCase()))
}

// ── 행동 프로필 → 프롬프트 텍스트 변환 ──────────────────────
const CAT_LABELS = { learning: '학습태도', social: '대인관계', habits: '생활습관', growth: '성장포인트' }
const PERSONALITY_LABELS = {
  introExtro:     ['매우 내향적', '내향적', '중립', '외향적', '매우 외향적'],
  passiveActive:  ['매우 소극적', '소극적', '중립', '적극적', '매우 적극적'],
  individualTeam: ['완전 개인형', '개인 선호', '중립', '팀 선호', '완전 팀형'],
}

function buildStudentBehaviorPrompt(b) {
  if (!b) return null
  const lines = ['[학생 행동 프로필]']

  // checks 맵 기반 (새 포맷)
  if (b.checks) {
    const itemMap = {} // id → label
    if (props.areaItems) {
      for (const items of Object.values(props.areaItems)) {
        for (const it of items) itemMap[it.id] = it.label
      }
    }
    for (const [catKey, catLabel] of Object.entries(CAT_LABELS)) {
      const catItems = (props.areaItems?.[catKey] ?? [])
      const checkedItems = catItems.filter(it => b.checks[it.id]?.checked)
      if (checkedItems.length) {
        const parts = checkedItems.map(it => {
          const memo = b.checks[it.id]?.memo
          return memo ? `${it.label}(${memo})` : it.label
        })
        lines.push(`• ${catLabel}: ${parts.join(', ')}`)
      }
    }
  }

  // 성격 스펙트럼
  if (b.personality) {
    const traits = Object.entries(b.personality).map(([key, val]) => {
      const idx = Math.round((val / 100) * 4)
      return PERSONALITY_LABELS[key]?.[idx]
    }).filter(Boolean)
    if (traits.length) lines.push(`• 성격 성향: ${traits.join(', ')}`)
  }

  if (b.semester1?.trim()) lines.push(`• 1학기 관찰: ${b.semester1.trim()}`)
  if (b.semester2?.trim()) lines.push(`• 2학기 관찰: ${b.semester2.trim()}`)
  if (b.episode?.trim())   lines.push(`• 특이사항/에피소드: ${b.episode.trim()}`)

  return lines.length > 1 ? lines.join('\n') : null
}

// 행동 프로필 / 교사 요구사항 / PDF는 각각 독립 블록으로 전송된다.
// 여기서는 행동 프로필 본문만 만들고(머리말은 백엔드가 붙임), 요구사항은 원문 그대로 넘긴다.
function buildBehaviorBlock() {
  if (!includeBehavior.value) return null
  const bp = buildStudentBehaviorPrompt(props.studentBehavior)
  if (!bp) return null
  return bp.replace(/^\[학생 행동 프로필\]\n/, '')
}

async function generate() {
  if (isMediaRequest(requirements.value)) {
    step.value = 'blocked'
    return
  }

  step.value = 'generating'
  errorMsg.value = ''
  result.value = ''
  // 마지막 사용값 기억 (실패해도 무시)
  aiStore.setLastGenBytes(genBytes.value).catch(() => {})
  try {
    const res = await aiStore.generateRecord({
      studentName:    props.studentName,
      areaName:       props.areaName,
      activityName:   props.activityName,
      currentContent: props.currentContent,
      byteLimit:      genBytes.value,
      areaId:         props.areaId,
      activityId:     props.activityId,
      studentId:      props.studentId,
      includePdf:      includePdf.value,
      studentBehavior: buildBehaviorBlock(),
      requirements:    requirements.value.trim() || null,
    })
    result.value           = res.text
    usedModel.value        = res.model
    promptTokens.value     = res.prompt_tokens
    completionTokens.value = res.completion_tokens
    totalTokens.value      = res.total_tokens
    sentSystemPrompt.value = res.system_prompt
    sentUserMessage.value  = res.user_message
    step.value = 'result'
  } catch (e) {
    errorMsg.value = String(e)
    step.value = 'error'
  }
}

function accept() {
  emit('accept', result.value)
  emit('close')
}

function byteLength(str) {
  if (!str) return 0
  return new TextEncoder().encode(str.replace(/\r/g, '').replace(/\n/g, '\r\n')).length
}
</script>

<template>
  <BaseModal
      title="AI 생기부 문구 생성"
      :label="selectedModelLabel || 'AI'"
      max-width="620px"
      max-height="85vh"
      @close="$emit('close')"
  >
    <div class="ai-modal-body">

      <!-- API 키 입력 -->
      <div v-if="step === 'api-key'" class="step-section">
        <p class="step-desc">OpenRouter API 키를 입력하세요. 키는 DB에 저장되며 이후 자동으로 사용됩니다.</p>
        <div class="key-input-row">
          <input
              v-model="apiKeyInput"
              :type="showKey ? 'text' : 'password'"
              class="key-input"
              placeholder="sk-or-v1-..."
              @keydown.enter="saveApiKey"
          />
          <button class="btn-icon" @click="showKey = !showKey">
            <Eye v-if="!showKey" :size="16"/><EyeOff v-else :size="16"/>
          </button>
        </div>
        <p class="key-hint">
          키 발급: <a href="https://openrouter.ai/settings/keys" target="_blank" class="key-link">openrouter.ai/settings/keys</a>
        </p>
      </div>

      <!-- 요구사항 폼 -->
      <div v-else-if="step === 'form'" class="step-section">
        <div class="info-row">
          <span class="info-chip">{{ studentName }}</span>
          <span class="info-sep">·</span>
          <span class="info-chip">{{ areaName }}</span>
          <span class="info-sep">·</span>
          <span class="info-chip">{{ activityName }}</span>
        </div>

        <div class="field">
          <label class="field-label">추가 요구사항 <span class="optional">(선택)</span></label>
          <textarea
              v-model="requirements"
              class="req-textarea"
              rows="4"
              placeholder="예: 수학적 사고력을 강조해줘, 리더십 역할을 부각해줘..."
          />
        </div>

        <!-- 작성 바이트 수 슬라이더 -->
        <div class="bytes-panel">
          <div class="bytes-panel-header">
            <span class="bytes-panel-title">작성 바이트 수</span>
            <span class="bytes-panel-value">{{ genBytes }} bytes <span class="bytes-panel-chars">(한글 약 {{ Math.floor(genBytes / 3) }}자)</span></span>
          </div>
          <input
              type="range"
              class="bytes-slider"
              v-model.number="genBytes"
              :min="GEN_BYTES_MIN"
              :max="GEN_BYTES_MAX"
              :step="GEN_BYTES_STEP"
          />
        </div>

        <!-- 행동 프로필 패널 -->
        <div class="ref-panel" :class="includeBehavior ? 'ref-panel--on' : ''">
          <div class="ref-panel-header">
            <div class="ref-panel-left">
              <Brain :size="15" class="ref-panel-icon"/>
              <span class="ref-panel-title">행동 프로필 참고</span>
              <span v-if="includeBehavior && hasBehavior" class="ref-badge">
                {{ behaviorSummary }}
              </span>
            </div>
            <button
                class="ref-switch"
                :class="includeBehavior ? 'ref-switch--on' : ''"
                @click="includeBehavior = !includeBehavior"
            >
              <span class="ref-switch-thumb"/>
              <span class="ref-switch-label">{{ includeBehavior ? 'ON' : 'OFF' }}</span>
            </button>
          </div>
          <p v-if="!hasBehavior" class="ref-panel-hint-off">
            행동 프로필 버튼에서 학생의 특성을 먼저 입력하면 AI가 더 정확한 문구를 생성합니다.
          </p>
          <p v-else-if="!includeBehavior" class="ref-panel-hint-off">
            ON으로 설정하면 학생의 행동 프로필이 AI에 전달됩니다.
          </p>
          <p v-else class="ref-panel-hint-on">
            학생의 행동 프로필이 AI 생성에 반영됩니다.
          </p>
        </div>

        <!-- PDF 분석 자료 패널 -->
        <div class="ref-panel" :class="includePdf ? 'ref-panel--on' : ''">
          <div class="ref-panel-header">
            <div class="ref-panel-left">
              <FileText :size="15" class="ref-panel-icon"/>
              <span class="ref-panel-title">PDF 분석 자료 참고</span>
              <span
                  v-if="includePdf && pdfNotesList.length"
                  class="ref-badge"
                  :title="pdfNotesList.map(n => `${n.enabled ? '✓' : '✗'} ${n.file_name}`).join('\n')"
              >
                {{ pdfNotesList.filter(n => n.enabled).length }}개 파일
              </span>
            </div>
            <button
                class="ref-switch"
                :class="includePdf ? 'ref-switch--on' : ''"
                @click="includePdf = !includePdf"
            >
              <span class="ref-switch-thumb"/>
              <span class="ref-switch-label">{{ includePdf ? 'ON' : 'OFF' }}</span>
            </button>
          </div>
          <p v-if="!pdfNotesList.length" class="ref-panel-hint-off">
            이 셀에 분석된 PDF가 없습니다. 셀의 PDF 분석 버튼 또는 학생 활동 PDF 분석에서 업로드하세요.
          </p>
          <p v-else-if="!includePdf" class="ref-panel-hint-off">
            ON으로 설정하면 PDF 분석 내용이 AI에 전달됩니다.
          </p>
          <p v-else class="ref-panel-hint-on">
            PDF 분석 내용({{ pdfNotesList.filter(n => n.enabled).length }}개 파일)이 AI 생성에 반영됩니다.
          </p>
        </div>
      </div>

      <!-- 생성 중 -->
      <div v-else-if="step === 'generating'" class="step-section step-center">
        <RefreshCw :size="28" class="spin-icon"/>
        <p class="step-desc">문구를 생성하는 중입니다...</p>
      </div>

      <!-- 결과 -->
      <div v-else-if="step === 'result'" class="step-section">
        <div class="result-meta">
          <span class="meta-item">{{ studentName }}</span>
          <span class="meta-sep">·</span>
          <span class="meta-item">{{ activityName }}</span>
          <span class="meta-sep">·</span>
          <span class="meta-bytes" :class="byteLength(result) > genBytes ? 'meta-bytes--over' : ''">
            {{ byteLength(result) }} / {{ genBytes }} Bytes
          </span>
        </div>
        <textarea v-model="result" class="result-textarea" rows="8"/>
        <div class="usage-bar">
          <span class="usage-model">{{ usedModel }}</span>
          <span class="usage-sep">|</span>
          <span class="usage-tokens">
            입력 {{ promptTokens.toLocaleString() }} + 출력 {{ completionTokens.toLocaleString() }} = 총 {{ totalTokens.toLocaleString() }} 토큰
          </span>
          <button class="btn-prompt-view" @click="showPrompt = !showPrompt">
            <FileSearch :size="12"/>
            {{ showPrompt ? '프롬프트 숨기기' : '전송된 프롬프트 보기' }}
          </button>
        </div>

        <!-- 실제 전송된 프롬프트 -->
        <div v-if="showPrompt" class="prompt-dump">
          <p class="prompt-dump-hint">
            AI에게 실제로 전달된 내용입니다. 비어 있는 항목은 자동으로 빠집니다.
          </p>
          <div class="prompt-block">
            <div class="prompt-block-head">
              <span>시스템 메시지 (지침)</span>
              <span class="prompt-block-size">{{ sentSystemPrompt.length.toLocaleString() }}자</span>
            </div>
            <pre class="prompt-block-body">{{ sentSystemPrompt }}</pre>
          </div>
          <div class="prompt-block">
            <div class="prompt-block-head">
              <span>사용자 메시지 (이번 건 자료)</span>
              <span class="prompt-block-size">{{ sentUserMessage.length.toLocaleString() }}자</span>
            </div>
            <pre class="prompt-block-body">{{ sentUserMessage }}</pre>
          </div>
        </div>
      </div>

      <!-- 에러 -->
      <div v-else-if="step === 'error'" class="step-section">
        <p class="error-msg">{{ errorMsg }}</p>
      </div>

      <!-- 차단: 미디어 생성 불가 -->
      <div v-else-if="step === 'blocked'" class="step-section step-center">
        <div class="blocked-box">
          <span class="blocked-icon">🚫</span>
          <p class="blocked-title">학교 재정상 불가능합니다.</p>
          <p class="blocked-desc">이미지·영상 생성은 지원하지 않습니다.<br>생기부 문구 작성 요청만 가능합니다.</p>
        </div>
      </div>

    </div>

    <template #footer>
      <div class="footer-row">
        <template v-if="step === 'api-key'">
          <button class="btn-secondary" @click="$emit('close')">취소</button>
          <button class="btn-primary" :disabled="!apiKeyInput.trim()" @click="saveApiKey">
            <Sparkles :size="15"/> 저장 후 계속
          </button>
        </template>
        <template v-else-if="step === 'form'">
          <button class="btn-secondary" @click="$emit('close')">취소</button>
          <button class="btn-primary" @click="generate">
            <Sparkles :size="15"/> 생성
          </button>
        </template>
        <template v-else-if="step === 'generating'">
          <button class="btn-secondary" @click="$emit('close')">취소</button>
        </template>
        <template v-else-if="step === 'result'">
          <button class="btn-secondary" @click="step = 'form'">
            <RefreshCw :size="14"/> 다시 설정
          </button>
          <button class="btn-ghost" @click="generate">
            <RefreshCw :size="14"/> 재생성
          </button>
          <button class="btn-primary" @click="accept">
            <Check :size="15"/> 적용
          </button>
        </template>
        <template v-else-if="step === 'error'">
          <button class="btn-secondary" @click="$emit('close')">닫기</button>
          <button class="btn-primary" @click="step = 'form'">다시 시도</button>
        </template>
        <template v-else-if="step === 'blocked'">
          <button class="btn-secondary" @click="$emit('close')">닫기</button>
          <button class="btn-primary" @click="step = 'form'">돌아가기</button>
        </template>
      </div>
    </template>
  </BaseModal>
</template>

<style scoped>
.ai-modal-body { padding: 20px 24px; min-height: 160px; }

.step-section { display: flex; flex-direction: column; gap: 14px; }
.step-center  { align-items: center; justify-content: center; min-height: 120px; }
.step-desc    { font-size: 14px; color: var(--tx-3); margin: 0; line-height: 1.6; }

/* API 키 */
.key-input-row { display: flex; gap: 8px; align-items: center; }
.key-input {
  flex: 1; padding: 10px 14px;
  background-color: var(--bg-2); border: 1px solid var(--bd-1);
  border-radius: 8px; color: var(--tx-1); font-size: 14px;
  outline: none; font-family: var(--font-mono);
}
.key-input:focus { border-color: rgba(var(--accent-rgb),.5); }
.key-hint { font-size: 12px; color: var(--tx-4); margin: 0; }
.key-link { color: var(--accent-text); text-decoration: none; }
.key-link:hover { text-decoration: underline; }

/* 폼 */
.info-row { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.info-chip {
  font-size: 13px; color: var(--accent-text);
  background-color: rgba(var(--accent-rgb),.1);
  border: 1px solid rgba(var(--accent-rgb),.2);
  border-radius: 6px; padding: 2px 8px;
}
.info-sep { color: var(--tx-5); font-size: 12px; }

.field { display: flex; flex-direction: column; gap: 6px; }
.field-label { font-size: 14px; font-weight: 600; color: var(--tx-3); display: flex; align-items: center; gap: 6px; }
.optional { font-size: 12px; color: var(--tx-4); font-weight: 400; }

.req-textarea {
  width: 100%; box-sizing: border-box; padding: 10px 12px;
  background-color: var(--bg-2); border: 1px solid var(--bd-1);
  border-radius: 8px; color: var(--tx-1); font-size: 14px;
  line-height: 1.6; resize: vertical; outline: none; font-family: inherit;
}
.req-textarea:focus { border-color: rgba(var(--accent-rgb),.5); }
.req-textarea::placeholder { color: var(--tx-5); }

/* 행동 프로필 패널 */
.ref-panel {
  border: 1.5px solid var(--bd-1);
  border-radius: 10px; padding: 12px 14px;
  background-color: var(--bg-0);
  transition: border-color .2s, background-color .2s;
}

/* 작성 바이트 수 슬라이더 */
.bytes-panel {
  border: 1.5px solid var(--bd-1);
  border-radius: 10px;
  padding: 12px 14px;
  background-color: var(--bg-0);
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.bytes-panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.bytes-panel-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--tx-2);
}
.bytes-panel-value {
  font-size: 13px;
  font-weight: 600;
  color: var(--accent-text);
}
.bytes-panel-chars {
  font-weight: 400;
  color: var(--tx-4);
}
.bytes-slider {
  width: 100%;
  cursor: pointer;
  accent-color: var(--accent-bright, #e0316e);
}
.ref-panel--on {
  border-color: rgba(var(--accent-rgb), 0.45);
  background-color: rgba(var(--accent-rgb), 0.05);
}
.ref-panel-header { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
.ref-panel-left   { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; flex: 1; }
.ref-panel-icon   { color: var(--accent-text); flex-shrink: 0; }
.ref-panel-title  { font-size: 14px; font-weight: 700; color: var(--tx-1); }

.ref-badge {
  font-size: 11px; font-weight: 600;
  padding: 2px 8px; border-radius: 20px;
  background-color: rgba(var(--accent-rgb), 0.12);
  color: var(--accent-text);
  border: 1px solid rgba(var(--accent-rgb), 0.3);
}

/* 슬라이드 스위치 */
.ref-switch {
  display: flex; align-items: center; gap: 6px;
  padding: 5px 10px 5px 6px; border-radius: 20px;
  border: 1.5px solid var(--bd-1); background-color: var(--bg-2);
  cursor: pointer; transition: border-color .2s, background-color .2s; flex-shrink: 0;
}
.ref-switch--on { border-color: rgba(var(--accent-rgb), 0.6); background-color: rgba(var(--accent-rgb), 0.12); }
.ref-switch-thumb {
  width: 24px; height: 14px; border-radius: 7px; background-color: var(--bd-1);
  position: relative; transition: background-color .2s; flex-shrink: 0;
}
.ref-switch-thumb::after {
  content: ''; position: absolute; top: 2px; left: 2px;
  width: 10px; height: 10px; border-radius: 50%;
  background-color: var(--tx-4); transition: transform .2s, background-color .2s;
}
.ref-switch--on .ref-switch-thumb { background-color: rgba(var(--accent-rgb), 0.3); }
.ref-switch--on .ref-switch-thumb::after { transform: translateX(10px); background-color: var(--accent-text); }
.ref-switch-label { font-size: 12px; font-weight: 700; color: var(--tx-4); letter-spacing: 0.04em; min-width: 20px; }
.ref-switch--on .ref-switch-label { color: var(--accent-text); }

.ref-panel-hint-off { font-size: 12px; color: var(--tx-5); margin: 8px 0 0 0; line-height: 1.5; }
.ref-panel-hint-on  { font-size: 12px; color: var(--tx-4); margin: 8px 0 0 0; }

/* 생성 중 */
.spin-icon { color: var(--accent-text); animation: spin 1s linear infinite; }
@keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }

/* 결과 */
.result-meta { display: flex; align-items: center; gap: 6px; font-size: 12px; }
.meta-item { color: var(--accent-text); }
.meta-sep  { color: var(--tx-5); }
.meta-bytes { color: var(--tx-4); }
.meta-bytes--over { color: var(--clr-red-text); font-weight: 600; }
.result-textarea {
  width: 100%; box-sizing: border-box; padding: 12px 14px;
  background-color: var(--bg-2); border: 1px solid var(--bd-1);
  border-radius: 8px; color: var(--tx-1); font-size: 15px;
  line-height: 1.6; resize: vertical; outline: none; min-height: 160px;
}
.result-textarea:focus { border-color: rgba(var(--accent-rgb),.5); }

.error-msg { color: var(--clr-red-text); font-size: 14px; line-height: 1.6; margin: 0; white-space: pre-wrap; }

/* 차단 */
.blocked-box {
  display: flex; flex-direction: column; align-items: center; gap: 10px;
  padding: 32px 24px; border: 1.5px solid var(--clr-red-border);
  border-radius: 14px; background-color: var(--clr-red-bg); text-align: center;
}
.blocked-icon  { font-size: 36px; line-height: 1; }
.blocked-title { font-size: 17px; font-weight: 700; color: var(--clr-red-text); margin: 0; }
.blocked-desc  { font-size: 13px; color: var(--tx-3); margin: 0; line-height: 1.6; }

.usage-bar { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background-color: var(--bg-0); border: 1px solid var(--bd-1); border-radius: 8px; font-size: 12px; }
.usage-model  { color: var(--accent-text); font-family: var(--font-mono); font-size: 11px; }
.usage-sep    { color: var(--tx-5); }
.usage-tokens { color: var(--tx-4); }

/* 전송된 프롬프트 확인 */
.btn-prompt-view {
  display: inline-flex; align-items: center; gap: 4px;
  margin-left: auto; padding: 3px 8px;
  border: 1px solid var(--bd-1); border-radius: 6px;
  background: none; color: var(--tx-3);
  font-size: 11px; cursor: pointer; white-space: nowrap;
  transition: background-color .15s, color .15s;
}
.btn-prompt-view:hover { background-color: rgba(var(--accent-rgb), 0.12); color: var(--accent-text); }

.prompt-dump { display: flex; flex-direction: column; gap: 10px; margin-top: 10px; }
.prompt-dump-hint { margin: 0; font-size: 12px; color: var(--tx-4); }
.prompt-block { border: 1px solid var(--bd-1); border-radius: 8px; overflow: hidden; }
.prompt-block-head {
  display: flex; justify-content: space-between; align-items: center;
  padding: 6px 10px; background-color: var(--bg-1);
  font-size: 12px; font-weight: 600; color: var(--tx-2);
  border-bottom: 1px solid var(--bd-1);
}
.prompt-block-size { font-weight: 400; color: var(--tx-4); }
.prompt-block-body {
  margin: 0; padding: 10px;
  max-height: 260px; overflow: auto;
  background-color: var(--bg-0);
  font-family: var(--font-mono);
  font-size: 11.5px; line-height: 1.6; color: var(--tx-3);
  white-space: pre-wrap; overflow-wrap: break-word;
}

/* 버튼 아이콘 */
.btn-icon { padding: 10px; background: none; border: 1px solid var(--bd-1); border-radius: 8px; color: var(--tx-3); cursor: pointer; display: flex; align-items: center; }
.btn-icon:hover { background-color: var(--bd-1); }

/* 푸터 */
.footer-row { display: flex; justify-content: flex-end; gap: 8px; padding: 16px 24px; }
.btn-primary {
  display: flex; align-items: center; gap: 6px; padding: 9px 18px;
  background-color: rgba(var(--accent-rgb),.85); border: none; border-radius: 8px;
  color: var(--tx-2); font-size: 14px; cursor: pointer; transition: background-color .15s;
}
.btn-primary:hover:not(:disabled) { background-color: rgba(var(--accent-rgb),1); }
.btn-primary:disabled { opacity: .4; cursor: not-allowed; }
.btn-secondary {
  display: flex; align-items: center; gap: 6px; padding: 9px 18px;
  background: none; border: 1px solid var(--bd-1); border-radius: 8px;
  color: var(--tx-3); font-size: 14px; cursor: pointer; transition: background-color .15s;
}
.btn-secondary:hover { background-color: var(--bd-1); color: var(--tx-2); }
.btn-ghost {
  display: flex; align-items: center; gap: 6px; padding: 9px 14px;
  background: none; border: none; border-radius: 8px; color: var(--tx-4);
  font-size: 14px; cursor: pointer;
}
.btn-ghost:hover { color: var(--tx-3); }
</style>
