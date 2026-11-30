<script lang="ts">
  import { tarefas, type Tarefa } from "$lib/tarefas.svelte";

  let { tarefa }: { tarefa: Tarefa } = $props();
  const ativa = $derived(tarefa.estado === "rodando" || tarefa.estado === "pausada");
  const pct = $derived(Math.round((tarefa.fracao ?? 0) * 100));
</script>

<div class="tarefa" data-estado={tarefa.estado}>
  <div class="topo">
    <strong>{tarefa.titulo}</strong>
    <span class="pct">{tarefa.fracao === null ? "…" : `${pct}%`}</span>
  </div>
  <div
    class="trilho"
    role="progressbar"
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={pct}
    aria-label={tarefa.titulo}
  >
    <div class="barra" style:width="{pct}%"></div>
  </div>
  <div class="rodape">
    <span class="msg">{tarefa.mensagem}</span>
    {#if ativa}
      <span class="acoes">
        <button onclick={() => tarefas.alternarPausa(tarefa)}>
          {tarefa.estado === "pausada" ? "Retomar" : "Pausar"}
        </button>
        <button class="perigo" onclick={() => tarefas.cancelar(tarefa.id)}>Cancelar</button>
      </span>
    {/if}
  </div>
</div>

<style>
  .tarefa {
    border: 1px solid var(--borda);
    border-radius: 8px;
    padding: 10px 12px;
    background: var(--superficie);
  }
  .topo,
  .rodape {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .pct {
    font-variant-numeric: tabular-nums;
    color: var(--texto-fraco);
  }
  .trilho {
    height: 6px;
    margin: 8px 0;
    border-radius: 3px;
    background: var(--trilho);
    overflow: hidden;
  }
  .barra {
    height: 100%;
    background: var(--destaque);
    transition: width 120ms linear;
  }
  [data-estado="pausada"] .barra {
    background: var(--aviso);
  }
  [data-estado="erro"] .barra,
  [data-estado="cancelada"] .barra {
    background: var(--perigo);
  }
  .msg {
    color: var(--texto-fraco);
    font-size: 0.85rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .acoes {
    display: flex;
    gap: 6px;
    flex-shrink: 0;
  }
</style>
