<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'

type Release = { tag: string; version: string; prerelease: boolean }
type OsKey = 'windows' | 'linux' | 'macos'
type ArchKey = 'x64' | 'x86' | 'arm64'

const FALLBACK_VERSION = '0.1.6-s4nsnf'
const REPO_RELEASES = 'https://api.github.com/repos/lamalang/lamalang/releases?per_page=100'
const RELEASES_PAGE = 'https://github.com/lamalang/lamalang/releases'
const INSTALLER_PS1 = 'https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.ps1'
const INSTALLER_SH = 'https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.sh'

const fallbackRelease: Release = {
  tag: `v${FALLBACK_VERSION}`,
  version: FALLBACK_VERSION,
  prerelease: FALLBACK_VERSION.includes('-')
}

const releases = ref<Release[]>([fallbackRelease])
const selectedTag = ref(fallbackRelease.tag)
const os = ref<OsKey>('windows')
const arch = ref<ArchKey>('x64')
const method = ref<'prebuilt' | 'command'>('prebuilt')
const copied = ref('')
const loading = ref(true)
const usedFallback = ref(false)

const osOptions: { key: OsKey; label: string; note: string }[] = [
  { key: 'windows', label: 'Windows', note: '' },
  { key: 'linux', label: 'Linux', note: '' },
  { key: 'macos', label: 'macOS', note: 'CI-built' }
]

const archOptions = computed<{ key: ArchKey; label: string; note: string }[]>(() => {
  if (os.value === 'windows') {
    return [
      { key: 'x64', label: 'x64', note: '64-bit' },
      { key: 'x86', label: 'x86', note: '32-bit' },
      { key: 'arm64', label: 'arm64', note: '' }
    ]
  }
  if (os.value === 'linux') {
    return [
      { key: 'x64', label: 'x64', note: '' },
      { key: 'arm64', label: 'arm64', note: '' },
      { key: 'x86', label: 'x86', note: '32-bit' }
    ]
  }
  return [
    { key: 'arm64', label: 'arm64', note: 'Apple Silicon' },
    { key: 'x64', label: 'x64', note: 'Intel' }
  ]
})

const selectedRelease = computed(
  () => releases.value.find((release) => release.tag === selectedTag.value) ?? releases.value[0]
)

type Download = { label: string; file: string; url: string; primary: boolean; note?: string }

const downloads = computed<Download[]>(() => {
  const version = selectedRelease.value.version
  const tag = selectedRelease.value.tag
  const base = `https://github.com/lamalang/lamalang/releases/download/${tag}/`
  const make = (label: string, file: string, primary = false, note = ''): Download => ({
    label,
    file,
    url: `${base}${file}`,
    primary,
    note
  })
  if (os.value === 'windows') {
    if (arch.value === 'x64') {
      return [
        make('Setup wizard', `lama-${version}-windows-x64-setup.exe`, true),
        make('Zip archive', `lama-${version}-windows-x64.zip`),
        make('Portable USB bundle (includes tcc/)', `lama-${version}-windows-x64-portable.zip`)
      ]
    }
    if (arch.value === 'x86') {
      return [
        make('Setup wizard', `lama-${version}-windows-x86-setup.exe`, true),
        make('Zip archive', `lama-${version}-windows-x86.zip`)
      ]
    }
    return [make('Zip archive (Windows on ARM)', `lama-${version}-windows-arm64.zip`, true)]
  }
  if (os.value === 'linux') {
    if (arch.value === 'x86') {
      return [make('Archive (.tar.gz)', `lama-${version}-linux-x86.tar.gz`, true)]
    }
    return [
      make('Archive (.tar.gz)', `lama-${version}-linux-${arch.value}.tar.gz`, true),
      make('Debian/Ubuntu (.deb)', `lama-${version}-linux-${arch.value}.deb`),
      make('Fedora/RHEL (.rpm)', `lama-${version}-linux-${arch.value}.rpm`)
    ]
  }
  return [
    make(`Archive (.tar.gz, ${arch.value === 'arm64' ? 'Apple Silicon' : 'Intel'})`, `lama-${version}-macos-${arch.value}.tar.gz`, true, 'Built by CI, not locally tested on Windows')
  ]
})

const isDefaultTag = computed(() => selectedTag.value === releases.value[0]?.tag)
const selectedTagNumber = computed(() => selectedRelease.value.tag.replace(/^v/i, ''))

const commandLine = computed(() => {
  const version = selectedTagNumber.value
  if (os.value === 'windows') {
    if (isDefaultTag.value) {
      return `irm ${INSTALLER_PS1} | iex`
    }
    return `& ([scriptblock]::Create((irm ${INSTALLER_PS1}))) -Version v${version}`
  }
  if (isDefaultTag.value) {
    return `curl -fsSL ${INSTALLER_SH} | sh`
  }
  return `curl -fsSL ${INSTALLER_SH} | sh -s -- --version v${version}`
})

const sumsUrl = computed(
  () => `https://github.com/lamalang/lamalang/releases/download/${selectedRelease.value.tag}/SHA256SUMS.txt`
)

function selectOs(next: OsKey) {
  os.value = next
  if (!archOptions.value.some((option) => option.key === arch.value)) {
    arch.value = archOptions.value[0].key
  }
}

async function copyText(text: string, key: string) {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
    } else {
      const area = document.createElement('textarea')
      area.value = text
      area.style.position = 'fixed'
      area.style.opacity = '0'
      document.body.appendChild(area)
      area.select()
      document.execCommand('copy')
      document.body.removeChild(area)
    }
    copied.value = key
    window.setTimeout(() => {
      if (copied.value === key) copied.value = ''
    }, 1600)
  } catch {
    copied.value = ''
  }
}

onMounted(async () => {
  try {
    const response = await fetch(REPO_RELEASES, {
      headers: { Accept: 'application/vnd.github+json' }
    })
    if (!response.ok) throw new Error(`HTTP ${response.status}`)
    const data = (await response.json()) as any[]
    const parsed: Release[] = []
    for (const item of data) {
      if (!item || item.draft || typeof item.tag_name !== 'string') continue
      const version = item.tag_name.replace(/^v/i, '')
      if (!/^[0-9A-Za-z][0-9A-Za-z.+~-]*$/.test(version)) continue
      parsed.push({
        tag: item.tag_name,
        version,
        prerelease: Boolean(item.prerelease) || version.includes('-')
      })
    }
    if (parsed.length > 0) {
      releases.value = parsed
      selectedTag.value = parsed[0].tag
      usedFallback.value = false
    } else {
      usedFallback.value = true
    }
  } catch {
    usedFallback.value = true
  } finally {
    loading.value = false
  }
})
</script>

<template>
  <div class="install-selector">
    <div class="is-row">
      <div class="is-field is-grow">
        <label for="lama-version">Version / channel</label>
        <select id="lama-version" v-model="selectedTag">
          <option v-for="release in releases" :key="release.tag" :value="release.tag">
            {{ release.tag }}{{ release.prerelease ? ' (prerelease)' : ' (stable)' }}
          </option>
        </select>
        <p class="is-hint">
          <template v-if="loading">Loading releases from GitHub...</template>
          <template v-else-if="usedFallback">
            Could not load releases. Showing the static fallback. See the
            <a :href="RELEASES_PAGE" target="_blank" rel="noreferrer">GitHub Releases page</a>.
          </template>
          <template v-else>
            Live release list from GitHub. Current choice: <strong>{{ selectedTag }}</strong>.
          </template>
        </p>
      </div>
    </div>

    <div class="is-field">
      <span class="is-label">Operating system</span>
      <div class="is-chips">
        <button
          v-for="option in osOptions"
          :key="option.key"
          type="button"
          class="is-chip"
          :class="{ active: os === option.key }"
          @click="selectOs(option.key)"
        >
          {{ option.label }}
          <span v-if="option.note" class="is-chip-note">{{ option.note }}</span>
        </button>
      </div>
    </div>

    <div class="is-field">
      <span class="is-label">Architecture</span>
      <div class="is-chips">
        <button
          v-for="option in archOptions"
          :key="option.key"
          type="button"
          class="is-chip"
          :class="{ active: arch === option.key }"
          @click="arch = option.key"
        >
          {{ option.label }}
          <span v-if="option.note" class="is-chip-note">{{ option.note }}</span>
        </button>
      </div>
    </div>

    <div class="is-field">
      <span class="is-label">Method</span>
      <div class="is-chips">
        <button
          type="button"
          class="is-chip"
          :class="{ active: method === 'prebuilt' }"
          @click="method = 'prebuilt'"
        >
          Prebuilt installer / package
        </button>
        <button
          type="button"
          class="is-chip"
          :class="{ active: method === 'command' }"
          @click="method = 'command'"
        >
          Command line
        </button>
      </div>
    </div>

    <div v-if="method === 'prebuilt'" class="is-panel">
      <a
        v-for="item in downloads"
        :key="item.file"
        class="is-download"
        :class="{ primary: item.primary }"
        :href="item.url"
        target="_blank"
        rel="noreferrer"
      >
        <span class="is-download-label">{{ item.label }}</span>
        <code>{{ item.file }}</code>
        <span v-if="item.note" class="is-download-note">{{ item.note }}</span>
      </a>
      <p class="is-hint">
        Checksums for every file are in
        <a :href="sumsUrl" target="_blank" rel="noreferrer">SHA256SUMS.txt</a>.
        All downloads are on the
        <a :href="RELEASES_PAGE" target="_blank" rel="noreferrer">Releases page</a>.
      </p>
    </div>

    <div v-else class="is-panel">
      <div class="is-command">
        <code>{{ commandLine }}</code>
        <button type="button" class="is-copy" @click="copyText(commandLine, 'command')">
          {{ copied === 'command' ? 'Copied' : 'Copy' }}
        </button>
      </div>
      <p v-if="os === 'macos'" class="is-hint">
        macOS archives are built by GitHub Actions CI on arm64 and Intel runners.
        They are not locally tested on Windows.
      </p>
      <p class="is-hint">
        The scripts accept <code>-Version</code> / <code>--version</code>,
        <code>-Channel</code> / <code>--channel</code>,
        <code>-InstallDir</code> / <code>--prefix</code>, and
        <code>-Uninstall</code> / <code>--uninstall</code>. See
        <a href="https://github.com/lamalang/lamalang/blob/master/installer/README.md" target="_blank" rel="noreferrer">
          installer/README.md
        </a>
        for the full list.
      </p>
    </div>
  </div>
</template>

<style scoped>
.install-selector {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px;
  margin: 20px 0;
  border: 1px solid var(--vp-c-divider);
  border-radius: 12px;
  background: var(--vp-c-bg-soft);
}

.is-row {
  display: flex;
  gap: 16px;
  flex-wrap: wrap;
}

.is-grow {
  flex: 1 1 260px;
}

.is-field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.is-field label,
.is-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--vp-c-text-2);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}

.install-selector select {
  width: 100%;
  padding: 8px 10px;
  border: 1px solid var(--vp-c-border);
  border-radius: 8px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
}

.is-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.is-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border: 1px solid var(--vp-c-border);
  border-radius: 999px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
  font-size: 14px;
  cursor: pointer;
  transition: border-color 0.15s ease, background 0.15s ease;
}

.is-chip:hover {
  border-color: var(--vp-c-brand-1);
}

.is-chip.active {
  border-color: var(--vp-c-brand-1);
  background: var(--vp-c-brand-soft);
  color: var(--vp-c-brand-1);
  font-weight: 600;
}

.is-chip-note {
  font-size: 12px;
  color: var(--vp-c-text-3);
}

.is-panel {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.is-download {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 12px 14px;
  border: 1px solid var(--vp-c-divider);
  border-radius: 10px;
  background: var(--vp-c-bg);
  text-decoration: none;
  transition: border-color 0.15s ease;
}

.is-download:hover {
  border-color: var(--vp-c-brand-1);
}

.is-download.primary {
  border-color: var(--vp-c-brand-1);
  background: var(--vp-c-brand-softer);
}

.is-download-label {
  font-weight: 600;
  color: var(--vp-c-text-1);
}

.is-download.primary .is-download-label {
  color: var(--vp-c-brand-1);
}

.is-download code,
.is-command code {
  font-size: 13px;
  color: var(--vp-c-text-2);
  overflow-wrap: anywhere;
}

.is-download-note {
  font-size: 12px;
  color: var(--vp-c-text-3);
}

.is-command {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--vp-c-border);
  border-radius: 8px;
  background: var(--vp-code-block-bg, var(--vp-c-bg));
}

.is-command code {
  flex: 1;
}

.is-copy {
  flex: none;
  padding: 5px 12px;
  border: 1px solid var(--vp-c-brand-1);
  border-radius: 6px;
  background: var(--vp-c-brand-soft);
  color: var(--vp-c-brand-1);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}

.is-hint {
  margin: 0;
  font-size: 13px;
  color: var(--vp-c-text-2);
}
</style>
