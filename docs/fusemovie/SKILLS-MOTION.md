# Skills de motion e edição para a IA do Fusemovie

Avaliação de 2026-12-05. Cada licença foi lida no LICENSE do próprio repositório. Entram só as skills
abertas que não exigem Remotion (licença própria), GSAP (licença "no charge", não aberta), After
Effects ou DaVinci. O HyperFrames (Apache-2.0) é tratado à parte.

## A embutir (todas MIT, fixadas pelo SHA)

| Repositório | SHA | Pastas |
|---|---|---|
| charlie947/motion-graphics-skills | `229022ebca76972e119e36ada23a1648d51665ab` | `skills/{motion-effects,vox-explainer,launch-video,milestone-reveal,title-sequence-3d,animated-chart,brand-intake,reel-export}` |
| iart-ai/motion-design-skills | `b85e50c4cef5ff17aa2187a10d49d2dae9226c74` | `skills/{animation-principles,beat-sync-editing,shot-composition,motion-art-direction,color-motion,motion-background}` |
| Mort1d/motion-graphics-skills | `7f0c3714dc81bea52644a5287c6350345009e579` | `skills/motion-graphics` (fontes OFL-1.1 junto) |
| Barty-Bart/motion-graphics | `3d83d987d658601d8a1269eb691622bdcd427335` | `skills/{motion-broll,explainer-default,explainer-engaging,explainer-high-energy,sound-effects}` (Geist OFL-1.1, ícones Lucide ISC) |

## Ficam de fora e por quê

- **Por marca de terceiros:**
  - `apple-launch-film`, que imita o visual da Apple;
  - `model-showdown`, que usa logos de terceiros.
- **Por citar Remotion ou After Effects:** `logo-animation`.
- **Pesada demais:** `object-separation` (SAM 2).
- **Dependem de Remotion:** video-shotcraft, claude-code-video-toolkit, explainer-video-skills e
  data-animation-skills.
- **Dependem de GSAP ou de serviços externos:** heditor e favstash.
- **Sem licença:** bidah/skill-set, wilwaldon e outros.

## Ao embutir

1. Copiar o LICENSE MIT de cada repositório junto das skills e registrar em `ATTRIBUTION.md`.
2. Procurar `remotion|after effects|davinci|resolve|gsap` e reescrever os trechos que dependem disso.
3. Trocar "npx skills add heygen-com/hyperframes" pelo HyperFrames que o próprio Fusemovie instala.
4. Ninguém do projeto roda o render ou o Chrome headless localmente; isso fica para o teste real do
   dono.

## Resultado (2026-12-06)

Entraram 14 skills: as 8 do charlie947 e as 6 do iart-ai, limpas de Remotion, After Effects e GSAP.
Ficaram de fora:
- **Mort1d:** depende de scripts com Chrome e de fontes.
- **Barty-Bart:**
  - os explainers têm um render próprio por Playwright;
  - o `motion-broll` traz fontes `.woff2`;
  - o `sound-effects` precisa de cerca de 120 arquivos `.ogg`.
