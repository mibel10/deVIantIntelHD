# WARP e Agility SDK no Windows x64

1. Extraia o ZIP completo, mantendo as pastas `WARP` e `D3D12`.
2. Teste em um Prompt nessa pasta: `Iniciar-WARP.bat --probe`.
3. Arraste seu executável de um dump autorizado para `Iniciar-WARP.bat`.
   Nenhum executável ou dado de jogo está incluído no ZIP.

`Iniciar-WARP.bat --system --probe` usa **o WARP do Windows**, sem Agility.
A execução com esse caminho fica disponível com
`Iniciar-WARP.bat --system "C:\jogo\game_scarlett_master.exe"`.
A opção antiga `VICTORY_D3D12_WARP=1` com `victory.exe` continua funcionando.
Não há tentativa silenciosa de trocar a DLL depois de inicializar o D3D12.

## Compatibilidade e diagnóstico

- **WARP 1.0.23 + Agility 1.621.0 (retail).** O executável
  `victory-warp.exe` exporta SDK 621 e o caminho relativo do D3D12Core,
  e carrega o WARP da subpasta por caminho absoluto antes do D3D12.
  O modo moderno recusa uma DLL diferente e exige SM 6.6 medido.
- A Microsoft documenta Agility no Windows 10 1909 ou posterior
  com atualização compatível. Para LTSC 21H2 19044, o uso dos
  exports evita depender de SetSDKVersion (documentado a partir de 20348).
  Isso **não equivale a testar o par das DLLs no build 19044.3324**.
  Se o Windows já tiver um WARP mais novo que o distribuído ou
  bloquear a carga, o erro aparece no teste e o modo de sistema
  continua disponível como processo separado.
- O WARP renderiza no **CPU**, não adiciona SM 6.6 à HD 4400.
  O i5-4210U com 4 GB não foi avaliado no CI. O perfil Series S
  conserva o perfil do jogo existente; não limita toda a memória
  do processo a 4 GB. Para um teste de baixo custo, rode `--probe` primeiro.
  No jogo, prefira paginação gerenciada pelo Windows em SSD, e não
  ative validação gráfica, gravação de quadros ou pré-compilação em massa.
  A tela preta e os FPS do título não são prova
  de que tenham sido renderizados frames do jogo.
- O teste confirma caminhos/versões, SM real, mesh nativo ou
  expansão por compute, barycentrics e fallback de triangle inputs.
  Ele executa um clear 4×4 e verifica a conclusão da fila e o estado
  do dispositivo. Não inicia o jogo.
- Expansão de mesh não cria suporte a SM 6.6: alguns shaders e os
  flags de heap indexado ainda exigem esse nível. Não se rotulam
  flags substitutas como suporte nativo; nenhuma capacidade é falsificada.

Fontes: [WARP 1.0.23](https://devblogs.microsoft.com/directx/warp-is-now-redistributable-with-your-windows-applications/),
[Agility 1.621](https://devblogs.microsoft.com/directx/agility-sdk-1-621-retail-and-shader-model-6-10/),
[carregamento e versões de Windows do Agility SDK](https://devblogs.microsoft.com/directx/gettingstarted-dx12agility/).
As DLLs são independentes, sem modificações, e com as licenças em `Licenses`.
Nenhuma DLL do Windows é substituída.
