<script lang="ts" module>
  export interface ItemMenu {
    rotulo: string;
    atalho?: string;
    perigo?: boolean;
    desativado?: boolean;
    acao: () => void;
  }
  export type EntradaMenu = ItemMenu | "separador";
</script>

<script lang="ts">
  import { tick } from "svelte";

  let {
    x,
    y,
    itens,
    fechar,
  }: { x: number; y: number; itens: EntradaMenu[]; fechar: () => void } = $props();

  let menu = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0 });

  // Mantém o menu dentro da janela e foca o primeiro item.
  $effect(() => {
    const px = x;
    const py = y;
    tick().then(() => {
      if (!menu) return;
      const r = menu.getBoundingClientRect();
      pos = {
        x: Math.min(px, window.innerWidth - r.width - 4),
        y: Math.min(py, window.innerHeight - r.height - 4),
      };
      menu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
    });
  });

  function executar(item: ItemMenu) {
    fechar();
    item.acao();
  }

  function teclado(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      fechar();
      return;
    }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const botoes = [...(menu?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    const i = botoes.indexOf(document.activeElement as HTMLButtonElement);
    const prox = e.key === "ArrowDown" ? (i + 1) % botoes.length : (i - 1 + botoes.length) % botoes.length;
    botoes[prox]?.focus();
  }
</script>

<svelte:window onblur={fechar} onresize={fechar} />

<!-- Camada que fecha o menu ao clicar fora -->
<div
  class="camada"
  role="presentation"
  onmousedown={fechar}
  oncontextmenu={(e) => {
    e.preventDefault();
    fechar();
  }}
></div>

<div
  class="menu"
  role="menu"
  tabindex="-1"
  bind:this={menu}
  style:left="{pos.x}px"
  style:top="{pos.y}px"
  onkeydown={teclado}
>
  {#each itens as item, i (i)}
    {#if item === "separador"}
      <div class="sep" role="separator"></div>
    {:else}
      <button
        role="menuitem"
        class:perigo={item.perigo}
        disabled={item.desativado}
        onclick={() => executar(item)}
      >
        <span>{item.rotulo}</span>
        {#if item.atalho}<kbd>{item.atalho}</kbd>{/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  .camada {
    position: fixed;
    inset: 0;
    z-index: 50;
  }
  .menu {
    position: fixed;
    z-index: 51;
    min-width: 220px;
    padding: 4px;
    background: var(--superficie);
    border: 1px solid var(--borda);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.18);
  }
  button {
    width: 100%;
    display: flex;
    justify-content: space-between;
    gap: 16px;
    border: none;
    background: none;
    border-radius: 4px;
    padding: 6px 10px;
    text-align: left;
  }
  button:hover:not(:disabled),
  button:focus-visible {
    background: var(--fundo);
    outline: none;
  }
  button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .perigo {
    color: var(--perigo);
  }
  kbd {
    font: inherit;
    font-size: 0.8rem;
    color: var(--texto-fraco);
  }
  .sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--borda);
  }
</style>
