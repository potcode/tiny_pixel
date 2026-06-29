<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import logoUrl from "./assets/tiny-pixel-logo.svg";

  const imageFilters = [
    {
      name: "Images",
      extensions: ["png", "jpg", "jpeg", "webp"]
    }
  ];

  let selectedPaths = [];
  let outputDir = "";
  let outputMode = "compressed";
  let preset = "balanced";
  let metadata = "remove";
  let concurrency = 2;
  let preserveStructure = true;
  let running = false;
  let message = "";
  let tools = {
    pngquant: { available: false, source: null },
    oxipng: { available: false, source: null },
    cjpeg: { available: false, source: null },
    djpeg: { available: false, source: null },
    cwebp: { available: false, source: null }
  };
  let tasks = [];
  let lastOutputPath = "";
  let confirmOverwrite = false;
  let resultScrollTop = 0;
  let isDragging = false;
  let showAdvanced = false;
  let refreshing = false;
  let batchTotal = 0;
  let batchSubfolder = true;
  let autoOpen = false;

  const resultRowHeight = 44;
  const resultViewportHeight = 420;
  const resultOverscan = 8;

  $: totalOriginal = tasks.reduce((sum, task) => sum + (task.originalSize || 0), 0);
  $: totalCompressed = tasks.reduce((sum, task) => sum + (task.compressedSize || 0), 0);
  $: successCount = tasks.filter((task) => task.status === "success").length;
  $: skippedCount = tasks.filter((task) => task.status === "skipped").length;
  $: failedCount = tasks.filter((task) => task.status === "failed").length;
  $: savings = totalOriginal > 0 && totalCompressed > 0
    ? ((totalOriginal - totalCompressed) / totalOriginal) * 100
    : 0;
  $: engineReady = [
    tools.pngquant.available,
    tools.oxipng.available,
    tools.cjpeg.available,
    tools.djpeg.available && tools.cwebp.available
  ].filter(Boolean).length;
  $: hasOutput = Boolean(lastOutputPath || outputDir);
  $: canStart = selectedPaths.length > 0 && !running;
  $: doneCount = tasks.filter(
    (task) => task.status === "success" || task.status === "skipped" || task.status === "failed"
  ).length;
  $: progressKnown = batchTotal > 0;
  $: progressPct = progressKnown ? Math.min(100, Math.round((doneCount / batchTotal) * 100)) : 0;
  $: visibleStart = Math.max(0, Math.floor(resultScrollTop / resultRowHeight) - resultOverscan);
  $: visibleCount = Math.ceil(resultViewportHeight / resultRowHeight) + resultOverscan * 2;
  $: visibleTasks = tasks.slice(visibleStart, visibleStart + visibleCount);
  $: topSpacerHeight = visibleStart * resultRowHeight;
  $: bottomSpacerHeight = Math.max(0, (tasks.length - visibleStart - visibleTasks.length) * resultRowHeight);

  onMount(async () => {
    if (!isTauriRuntime()) {
      message = "当前是浏览器预览模式，请用 npm run tauri:dev 启动桌面能力";
      return;
    }

    await refreshTools();

    const unlistenTask = await listen("task-updated", (event) => {
      upsertTask(event.payload);
      if (event.payload.outputPath) {
        lastOutputPath = event.payload.outputPath;
      }
    });

    const unlistenFinished = await listen("batch-finished", () => {
      running = false;
      message = "压缩任务已完成";
      if (autoOpen && lastOutputPath) {
        invoke("reveal_path", { path: lastOutputPath }).catch(() => {});
      }
    });

    const unlistenDrop = await getCurrentWindow().onDragDropEvent((event) => {
      const kind = event.payload?.type;
      if (kind === "enter" || kind === "over") {
        isDragging = true;
      } else if (kind === "drop") {
        isDragging = false;
        addPaths(event.payload.paths || []);
      } else if (kind === "leave") {
        isDragging = false;
      }
    });

    return () => {
      unlistenTask();
      unlistenFinished();
      unlistenDrop();
    };
  });

  async function refreshTools() {
    if (!isTauriRuntime()) return;
    try {
      tools = await invoke("check_tools");
    } catch (error) {
      message = String(error);
    }
  }

  async function handleRefresh() {
    if (refreshing) return;
    refreshing = true;
    try {
      await refreshTools();
    } finally {
      setTimeout(() => (refreshing = false), 450);
    }
  }

  async function chooseFiles() {
    if (!isTauriRuntime()) return;
    const result = await open({
      multiple: true,
      directory: false,
      filters: imageFilters
    });
    addPaths(Array.isArray(result) ? result : result ? [result] : []);
  }

  async function chooseFolder() {
    if (!isTauriRuntime()) return;
    const result = await open({
      multiple: true,
      directory: true
    });
    addPaths(Array.isArray(result) ? result : result ? [result] : []);
  }

  async function chooseOutputDir() {
    if (!isTauriRuntime()) return;
    const result = await open({
      multiple: false,
      directory: true
    });
    if (result) {
      outputDir = result;
      outputMode = "custom";
    }
  }

  function addPaths(paths) {
    const merged = new Set([...selectedPaths, ...paths]);
    selectedPaths = Array.from(merged);
    if (paths.length) {
      message = `已添加 ${paths.length} 个路径`;
    }
  }

  function removePath(path) {
    selectedPaths = selectedPaths.filter((item) => item !== path);
    if (selectedPaths.length) {
      message = `已添加 ${selectedPaths.length} 个路径`;
    } else {
      // emptying the queue returns the workspace to its initial state, same as 清空
      tasks = [];
      lastOutputPath = "";
      message = "";
    }
  }

  function clearAll() {
    if (running) return;
    selectedPaths = [];
    tasks = [];
    message = "";
    lastOutputPath = "";
  }

  async function startCompression() {
    if (!isTauriRuntime()) {
      message = "请用桌面应用模式启动后再压缩";
      return;
    }
    if (!selectedPaths.length) {
      message = "请先添加图片或文件夹";
      return;
    }
    if (outputMode === "custom" && !outputDir) {
      message = "请选择输出目录";
      return;
    }
    if (outputMode === "overwrite" && !confirmOverwrite) {
      message = "覆盖原图前需要先勾选确认，应用会为每张原图生成备份";
      return;
    }

    running = true;
    tasks = [];
    batchTotal = 0;
    lastOutputPath = "";
    message = "正在扫描图片并启动压缩任务";

    try {
      const result = await invoke("start_compression", {
        paths: selectedPaths,
        options: {
          outputDir: outputMode === "custom" ? outputDir : null,
          outputMode,
          preset,
          metadata,
          concurrency: Number(concurrency),
          preserveStructure,
          batchFolder:
            outputMode !== "overwrite" && batchSubfolder ? batchFolderName() : null
        }
      });
      batchTotal = result.total || 0;
      message = `批次 ${result.batchId} 已启动，共 ${result.total} 张图片`;
    } catch (error) {
      running = false;
      message = String(error);
    }
  }

  async function openOutput() {
    if (!isTauriRuntime()) return;
    const target = lastOutputPath || outputDir;
    if (!target) {
      message = "还没有可打开的输出目录";
      return;
    }
    try {
      await invoke("reveal_path", { path: target });
    } catch (error) {
      message = String(error);
    }
  }

  function upsertTask(task) {
    const next = tasks.filter((item) => item.id !== task.id);
    next.push(task);
    tasks = next.sort((a, b) => a.id - b.id);
  }

  function formatBytes(value) {
    if (!value) return "-";
    const units = ["B", "KB", "MB", "GB"];
    let size = value;
    let unit = 0;
    while (size >= 1024 && unit < units.length - 1) {
      size /= 1024;
      unit += 1;
    }
    return `${size.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
  }

  function statusText(status) {
    return {
      success: "完成",
      skipped: "已最优",
      failed: "失败",
      compressing: "压缩中"
    }[status] || status || "等待";
  }

  function pathName(path) {
    return path.split(/[\\/]/).pop() || path;
  }

  function batchFolderName() {
    const d = new Date();
    const p = (n) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}-${p(d.getMinutes())}-${p(d.getSeconds())}`;
  }

  function onResultsScroll(event) {
    resultScrollTop = event.currentTarget.scrollTop;
  }

  function toolText(tool, optional = false) {
    if (tool.available) return tool.source === "bundled" ? "内置" : "PATH";
    return optional ? "可选" : "缺失";
  }

  function isTauriRuntime() {
    return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
  }
</script>

<main class="shell">
  <header class="topbar">
    <div class="brand">
      <div class="logo" aria-hidden="true">
        <img src={logoUrl} alt="" />
      </div>
      <div class="brand-text">
        <h1>Tiny Pixel</h1>
        <p>本地压缩 PNG · JPEG · WebP，默认保留原图</p>
      </div>
    </div>
    <div class="actions">
      <button class="ghost" on:click={openOutput} disabled={!hasOutput} title={hasOutput ? "打开输出目录" : "压缩完成后可打开输出目录"}>
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>
        打开输出
      </button>
      <button class="primary" class:is-running={running} disabled={!canStart} on:click={startCompression}>
        {#if running}
          <span class="spinner" aria-hidden="true"></span>
          压缩中
        {:else}
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4l14 8-14 8z"/></svg>
          {selectedPaths.length ? `压缩 ${selectedPaths.length} 张` : "开始压缩"}
        {/if}
      </button>
    </div>
  </header>

  <section class="workspace">
    <aside class="controls">
      <div
        class="dropzone"
        class:dragging={isDragging}
        role="button"
        tabindex="0"
        on:click={chooseFiles}
        on:keydown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); chooseFiles(); } }}
      >
        <div class="dropmark" aria-hidden="true">
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V4"/><path d="M7 9l5-5 5 5"/><path d="M4 16v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg>
        </div>
        <strong>{isDragging ? "松开即可添加" : "拖入图片，或点击选择"}</strong>
        <small>支持 PNG · JPEG · WebP，可批量</small>
      </div>

      <div class="button-row">
        <button on:click={chooseFiles}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="M21 15l-5-5L5 21"/></svg>
          选择图片
        </button>
        <button on:click={chooseFolder}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>
          选择文件夹
        </button>
      </div>

      <div class="control">
        <span class="control-label">压缩预设</span>
        <div class="segmented" role="group" aria-label="压缩预设">
          <button type="button" class:selected={preset === "quality"} on:click={() => (preset = "quality")} disabled={running}>高质量</button>
          <button type="button" class:selected={preset === "balanced"} on:click={() => (preset = "balanced")} disabled={running}>均衡</button>
          <button type="button" class:selected={preset === "compact"} on:click={() => (preset = "compact")} disabled={running}>极限</button>
        </div>
      </div>

      <div class="control">
        <span class="control-label">元数据</span>
        <div class="segmented" role="group" aria-label="元数据">
          <button type="button" class:selected={metadata === "remove"} on:click={() => (metadata = "remove")} disabled={running}>移除</button>
          <button type="button" class:selected={metadata === "keep"} on:click={() => (metadata = "keep")} disabled={running}>尽量保留</button>
        </div>
        <span class="control-hint">
          {metadata === "remove"
            ? "去掉拍摄信息与定位，文件更小、更私密"
            : "保留版权、色彩配置等信息，文件略大"}
        </span>
      </div>

      <div class="control">
        <span class="control-label">输出位置</span>
        <div class="radio-group">
          <label class="radio" class:active={outputMode === "compressed"}>
            <input type="radio" bind:group={outputMode} value="compressed" disabled={running} />
            原目录 tiny_compressed 文件夹
          </label>

          <label class="radio" class:active={outputMode === "custom"}>
            <input type="radio" bind:group={outputMode} value="custom" disabled={running} />
            指定输出目录
          </label>
          {#if outputMode === "custom"}
            <div class="radio-extra">
              <button class="wide" on:click={chooseOutputDir} disabled={running}>
                <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>
                选择目录…
              </button>
              {#if outputDir}
                <p class="path" title={outputDir}>{outputDir}</p>
              {/if}
            </div>
          {/if}

          <label class="radio danger" class:active={outputMode === "overwrite"}>
            <input type="radio" bind:group={outputMode} value="overwrite" disabled={running} />
            覆盖原图并生成备份
          </label>
          {#if outputMode === "overwrite"}
            <div class="radio-extra">
              <label class="confirm">
                <input type="checkbox" bind:checked={confirmOverwrite} disabled={running} />
                我确认要覆盖原图，并接受应用为每张图片生成 `.bak` 备份。
              </label>
            </div>
          {/if}
        </div>
      </div>

      <label class="check-row">
        <input type="checkbox" bind:checked={preserveStructure} disabled={running} />
        <span>保持文件夹结构</span>
      </label>

      <div class="advanced">
        <button type="button" class="disclosure" class:open={showAdvanced} on:click={() => (showAdvanced = !showAdvanced)}>
          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>
          高级设置
        </button>
        {#if showAdvanced}
          <div class="advanced-body">
            <div class="control">
              <span class="control-label label-row">并发任务<span class="range-value">{concurrency}</span></span>
              <input type="range" min="1" max="8" bind:value={concurrency} disabled={running} />
              <span class="control-hint">
                {concurrency <= 2
                  ? "稳妥，适合少量图片"
                  : concurrency <= 5
                  ? "更快，适合批量处理"
                  : "最快，会占用较多 CPU"}
              </span>
            </div>

            <div class="control">
              <label class="check-row">
                <input type="checkbox" bind:checked={batchSubfolder} disabled={running} />
                <span>每批单独子文件夹</span>
              </label>
              <span class="control-hint">按时间戳分文件夹，便于找到这一批，例如 tiny_compressed/2026-06-29 14-30-05</span>
            </div>

            <div class="control">
              <label class="check-row">
                <input type="checkbox" bind:checked={autoOpen} disabled={running} />
                <span>压缩完成后自动打开文件夹</span>
              </label>
              <span class="control-hint">完成后在访达中定位到本批输出</span>
            </div>
          </div>
        {/if}
      </div>
    </aside>

    <section class="main-panel">
      {#if running}
        <div class="progress">
          <div class="progress-head">
            <span class="progress-label"><span class="progress-dot" aria-hidden="true"></span>处理中</span>
            <span class="progress-count">{doneCount} / {progressKnown ? batchTotal : "…"} 张</span>
          </div>
          <div class="progress-track">
            <div class="progress-fill" style={`width: ${progressPct}%`}></div>
          </div>
        </div>
      {/if}

      {#if tasks.length}
        <div class="summary">
          <div class="stat"><span>待处理</span><strong>{selectedPaths.length}</strong></div>
          <div class="stat"><span>完成</span><strong class="pos">{successCount}</strong></div>
          <div class="stat"><span>已最优</span><strong>{skippedCount}</strong></div>
          <div class="stat"><span>失败</span><strong class:neg={failedCount > 0}>{failedCount}</strong></div>
          <div class="stat hero">
            <span>总节省</span>
            <strong>{savings ? `${savings.toFixed(1)}%` : "—"}</strong>
            <small>{formatBytes(totalOriginal)} → {formatBytes(totalCompressed)}</small>
          </div>
        </div>
      {/if}

      {#if message}
        <p class="message">{message}</p>
      {/if}

      {#if selectedPaths.length}
        <section class="path-list">
          <div class="section-title">
            <h2>输入 <span class="count">{selectedPaths.length}</span></h2>
            <button class="text" disabled={running} on:click={clearAll}>清空</button>
          </div>
          <div class="path-items">
            {#each selectedPaths as path}
              <div class="path-item">
                <svg class="file-icon" viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/></svg>
                <span title={path}>{pathName(path)}</span>
                <button class="icon-btn" disabled={running} on:click={() => removePath(path)} title="移除">
                  <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18M6 6l12 12"/></svg>
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      <section class="results">
        {#if tasks.length}
          <div class="section-title">
            <h2>结果</h2>
            <span>{formatBytes(totalOriginal)} → {formatBytes(totalCompressed)}</span>
          </div>

          <div class="table">
            <div class="row head">
              <span>文件</span>
              <span>格式</span>
              <span>原大小</span>
              <span>压缩后</span>
              <span>节省</span>
              <span>状态</span>
            </div>

            <div class="table-body" on:scroll={onResultsScroll}>
              <div style={`height: ${topSpacerHeight}px`}></div>
              {#each visibleTasks as task}
                <div class="row" class:failed={task.status === "failed"} class:skipped={task.status === "skipped"}>
                  <span title={task.inputPath}>{task.fileName}</span>
                  <span><span class="fmt">{task.format}</span></span>
                  <span>{formatBytes(task.originalSize)}</span>
                  <span>{formatBytes(task.compressedSize)}</span>
                  <span class="savings">{task.savingsPercent ? `${task.savingsPercent.toFixed(1)}%` : "-"}</span>
                  <span title={task.status === "skipped" ? "已经压缩到极致，无需再压" : (task.message || "")}><span class="badge badge-{task.status}">{statusText(task.status)}</span></span>
                </div>
              {/each}
              <div style={`height: ${bottomSpacerHeight}px`}></div>
            </div>
          </div>
        {:else}
          <div class="results-empty" class:dragging={isDragging}>
            <div class="empty-badge" aria-hidden="true">
              <svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                <path d="M8 4H6a2 2 0 0 0-2 2v2"/>
                <path d="M16 4h2a2 2 0 0 1 2 2v2"/>
                <path d="M8 20H6a2 2 0 0 1-2-2v-2"/>
                <path d="M16 20h2a2 2 0 0 0 2-2v-2"/>
                <path d="M12 8.5v6"/>
                <path d="M9.2 11.7 12 14.5l2.8-2.8"/>
              </svg>
            </div>
            {#if selectedPaths.length}
              <h3 class="empty-title">已就绪 · {selectedPaths.length} 项</h3>
              <p class="empty-sub">点右上「压缩 {selectedPaths.length} 张」开始，结果会实时显示在这里</p>
            {:else}
              <h3 class="empty-title">{isDragging ? "松开即可添加" : "把图片拖到这里"}</h3>
              <p class="empty-sub">或从左侧选择图片 / 文件夹，结果实时显示在这里</p>
              <div class="empty-chips">
                <span class="chip">PNG</span>
                <span class="chip">JPEG</span>
                <span class="chip">WebP</span>
              </div>
            {/if}
          </div>
        {/if}
      </section>
    </section>
  </section>

  <footer class="statusbar">
    <span class="status-label">引擎</span>
    <span class="status-count">{engineReady}/4 就绪</span>
    <span class="status-sep" aria-hidden="true"></span>
    <div class="status-pills">
      <span class="pill" class:ok={tools.pngquant.available}><i></i>pngquant<em>{toolText(tools.pngquant)}</em></span>
      <span class="pill" class:ok={tools.oxipng.available}><i></i>oxipng<em>{toolText(tools.oxipng, true)}</em></span>
      <span class="pill" class:ok={tools.cjpeg.available}><i></i>mozjpeg<em>{toolText(tools.cjpeg)}</em></span>
      <span class="pill" class:ok={tools.djpeg.available && tools.cwebp.available}><i></i>djpeg / cwebp<em>{toolText(tools.djpeg)} / {toolText(tools.cwebp)}</em></span>
    </div>
    <button class="status-refresh" class:spinning={refreshing} on:click={handleRefresh} disabled={refreshing} title="重新检测压缩工具" aria-label="重新检测压缩工具">
      <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/></svg>
    </button>
  </footer>
</main>
