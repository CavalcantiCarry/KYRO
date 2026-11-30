<script lang="ts">
  import { onMount } from "svelte";
  import { tarefas } from "$lib/tarefas.svelte";
  import { inst } from "./estadoInstalador.svelte";
  import type { AppCatalogo } from "$lib/api";

  let filtro = $state("");
  let semIcone = $state<Set<string>>(new Set());

  function iconeFaltou(k: string) {
    semIcone = new Set(semIcone).add(k);
  }

  /** Nome do arquivo do ícone: ID em minúsculas, trocando caracteres especiais por "_". */
  function arquivoIcone(k: string) {
    return `/icones/${k.replace(/[^a-z0-9.-]/g, "_")}.png`;
  }

  const tarefa = $derived(inst.tarefaId === null ? undefined : tarefas.buscar(inst.tarefaId));
  const rodando = $derived(tarefa?.estado === "rodando" || tarefa?.estado === "pausada");

  const categorias = $derived.by(() => {
    const f = filtro.trim().toLowerCase();
    const mapa = new Map<string, AppCatalogo[]>();
    for (const a of inst.catalogo) {
      if (f && !a.nome.toLowerCase().includes(f) && !a.categoria.toLowerCase().includes(f)) continue;
      if (!mapa.has(a.categoria)) mapa.set(a.categoria, []);
      mapa.get(a.categoria)!.push(a);
    }
    return [...mapa.entries()];
  });

  const comAtualizacao = $derived(inst.catalogo.filter((a) => inst.instalado(a.id)?.disponivel));
  const nSel = $derived(inst.selecionados.size);
  const resultado = $derived(
    tarefa?.estado === "concluida" ? (tarefa.resultado as { ok: number; erros: number; em_dia: number; total: number }) : null,
  );

  onMount(() => {
    inst.iniciar();
  });

  // Ao terminar uma instalação, atualiza o status do PC.
  let ultimoFim: number | null = null;
  $effect(() => {
    const t = tarefa;
    if (t && t.estado !== "rodando" && t.estado !== "pausada" && ultimoFim !== t.id) {
      ultimoFim = t.id;
      inst.verificar();
    }
  });

  async function instalar() {
    const id = await inst.instalar();
    if (id !== null) tarefas.registrar(id, `Instalando ${nSel} app(s)`);
  }

  function selecionarAtualizacoes() {
    const s = new Set(inst.selecionados);
    for (const a of comAtualizacao) s.add(a.id.toLowerCase());
    inst.definirSelecao(s);
  }

  function selecionarCategoria(apps: AppCatalogo[], marcar: boolean) {
    const s = new Set(inst.selecionados);
    for (const a of apps) {
      if (marcar) s.add(a.id.toLowerCase());
      else s.delete(a.id.toLowerCase());
    }
    inst.definirSelecao(s);
  }

  const ICONE: Record<string, string> = {
    aguardando: "⏳",
    instalando: "⬇️",
    atualizando: "🔄",
    concluido: "✅",
    atualizado: "✔️",
    erro: "❌",
  };
</script>

<div class="topo">
  <input type="search" placeholder="Buscar app…" bind:value={filtro} aria-label="Buscar app" />
  <button onclick={() => inst.verificar()} disabled={inst.verificando || rodando}>
    {inst.verificando ? "Verificando…" : "↻ Verificar instalados"}
  </button>
  <button onclick={selecionarAtualizacoes} disabled={!comAtualizacao.length || rodando}>
    Selecionar atualizações ({comAtualizacao.length})
  </button>
  <button onclick={() => inst.definirSelecao(new Set())} disabled={!nSel || rodando}>Limpar seleção</button>
  <button class="primario grande" onclick={instalar} disabled={!nSel || rodando || !inst.status?.winget}>
    {rodando ? "Instalando…" : `Instalar / atualizar (${nSel})`}
  </button>
</div>

<p class="info">
  Os apps vêm do <strong>winget</strong>, o gerenciador de pacotes oficial da Microsoft, ou — os marcados
  <strong>GitHub</strong> — da release oficial do próprio projeto. Em ambos o instalador é baixado da fonte oficial e
  conferido (hash SHA-256) antes de rodar. Apps já atualizados são pulados. Alguns instaladores podem pedir permissão de
  administrador.
  {#if inst.status?.winget}<span class="fraco">winget {inst.status.winget}</span>{/if}
</p>

{#if inst.erro}
  <p class="erro" role="alert">{inst.erro}</p>
{/if}
{#if inst.status && !inst.status.winget}
  <p class="erro" role="alert">
    O winget não foi encontrado. Instale ou atualize o "Instalador de Aplicativo" (App Installer) pela Microsoft Store.
  </p>
{/if}

{#if tarefa && (rodando || resultado || tarefa.estado === "erro" || tarefa.estado === "cancelada")}
  <div class="painel" role="status">
    {#if rodando}
      <strong>{tarefa.mensagem}</strong>
      <span class="fraco">— você pode pausar ou cancelar no painel de tarefas; o app em andamento termina antes de parar.</span>
    {:else if resultado}
      <strong>Concluído:</strong> {resultado.ok} instalado(s)/atualizado(s), {resultado.em_dia} já em dia{#if resultado.erros}, <span class="erro">{resultado.erros} com erro</span>{/if}.
    {:else if tarefa.estado === "cancelada"}
      <strong>Cancelado.</strong>
    {:else}
      <span class="erro">{tarefa.mensagem}</span>
    {/if}
  </div>
{/if}

<div class="grade">
  {#each categorias as [cat, apps] (cat)}
    {@const todos = apps.every((a) => inst.selecionados.has(a.id.toLowerCase()))}
    <section class="categoria">
      <header>
        <h3>{cat}</h3>
        <button class="link" disabled={rodando} onclick={() => selecionarCategoria(apps, !todos)}>
          {todos ? "desmarcar" : "marcar todos"}
        </button>
      </header>
      <ul>
        {#each apps as a (a.id)}
          {@const k = a.id.toLowerCase()}
          {@const i = inst.instalado(a.id)}
          {@const item = inst.itens[k]}
          <li>
            <label class:marcado={inst.selecionados.has(k)}>
              <input type="checkbox" checked={inst.selecionados.has(k)} disabled={rodando} onchange={() => inst.alternar(a.id)} />
              {#if semIcone.has(k)}
                <span class="icone letra" aria-hidden="true">{a.nome[0]}</span>
              {:else}
                <img class="icone" src={arquivoIcone(k)} alt="" loading="lazy" onerror={() => iconeFaltou(k)} />
              {/if}
              <span class="nome">{a.nome}</span>
              {#if a.fonte.tipo === "github"}
                <span class="selo github" title="Release oficial em github.com/{a.fonte.repo} (SHA-256 conferido)">GitHub</span>
              {/if}
              {#if item}
                <span class="estado e-{item.estado}" title={item.mensagem}>{ICONE[item.estado]} {item.mensagem || item.estado}</span>
              {:else if i?.disponivel}
                <span class="selo atualizar" title="Instalado {i.versao}">↑ {i.disponivel}</span>
              {:else if i}
                <span class="selo instalado" title="Versão {i.versao}">instalado</span>
              {/if}
            </label>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  {#if !categorias.length && inst.catalogo.length}
    <p class="fraco">Nenhum app encontrado para "{filtro}".</p>
  {/if}
</div>

<style>
  .topo {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
  }
  .topo input[type="search"] {
    flex: 1;
    min-width: 180px;
  }
  .grande {
    font-weight: 600;
  }
  .info {
    font-size: 0.85rem;
    color: var(--texto-fraco);
    margin: 10px 0;
  }
  .fraco {
    color: var(--texto-fraco);
  }
  .erro {
    color: var(--perigo);
  }
  .painel {
    border: 1px solid var(--borda);
    border-left: 3px solid var(--destaque);
    border-radius: 6px;
    padding: 8px 12px;
    margin-bottom: 12px;
  }
  .grade {
    columns: 260px;
    column-gap: 16px;
  }
  .categoria {
    break-inside: avoid;
    margin-bottom: 16px;
    border: 1px solid var(--borda);
    border-radius: 8px;
    padding: 8px 10px;
  }
  .categoria header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  h3 {
    margin: 0 0 4px;
    font-size: 0.95rem;
  }
  .link {
    border: none;
    background: none;
    color: var(--destaque);
    padding: 0;
    font-size: 0.8rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 4px;
    border-radius: 4px;
    cursor: pointer;
  }
  label:hover {
    background: var(--fundo);
  }
  label input {
    padding: 0;
  }
  .icone {
    width: 20px;
    height: 20px;
    flex-shrink: 0;
    object-fit: contain;
    border-radius: 4px;
  }
  .letra {
    display: inline-grid;
    place-items: center;
    background: var(--destaque);
    color: var(--destaque-texto);
    font-size: 0.75rem;
    font-weight: 700;
  }
  .nome {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .marcado .nome {
    font-weight: 600;
  }
  .selo,
  .estado {
    font-size: 0.75rem;
    white-space: nowrap;
    max-width: 55%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .selo {
    border: 1px solid var(--borda);
    border-radius: 999px;
    padding: 0 6px;
  }
  .instalado {
    color: var(--texto-fraco);
  }
  .github {
    color: var(--texto-fraco);
    font-size: 0.7rem;
  }
  .atualizar {
    color: var(--destaque);
    border-color: var(--destaque);
  }
  .e-erro {
    color: var(--perigo);
  }
  .e-concluido,
  .e-atualizado {
    color: var(--texto-fraco);
  }
</style>
