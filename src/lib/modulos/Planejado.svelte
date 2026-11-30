<script lang="ts">
  import type { ModuloInfo } from "$lib/api";

  let { modulo }: { modulo: ModuloInfo } = $props();
</script>

<div class="vazio">
  <div class="icone" aria-hidden="true">{modulo.icone}</div>
  <h2>Em breve</h2>
  <p>{modulo.descricao}</p>
  <p class="fraco">Este módulo ainda está em planejamento.</p>
</div>

<style>
  .vazio {
    text-align: center;
    padding: 48px 16px;
  }
  .icone {
    font-size: 3rem;
  }
  .fraco {
    color: var(--texto-fraco);
  }
</style>
