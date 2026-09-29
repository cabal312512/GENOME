# Related work checked 2026-09-29

- [Li et al., diffvg, SIGGRAPH Asia 2020](https://people.csail.mit.edu/tzumao/diffvg/)
  and [author implementation](https://github.com/BachiLi/diffvg): differentiable
  rasterization and fitting of vector graphics. This project does not reproduce
  its renderer or claim learned semantic layers; integer partitions are a much
  narrower representation.
- [Efros/Freeman, Image Quilting, SIGGRAPH 2001](https://people.eecs.berkeley.edu/~efros/research/quilting.html):
  exemplar patches and boundary cuts synthesize texture. Sparse periodic fields
  below have editable frequency parameters but lose irregular detail. They are
  not a replacement for patch synthesis. No patch code was copied.
- [Moisan, Periodic plus Smooth Image Decomposition, 2011, author code](https://helios2.mi.parisdescartes.fr/~moisan/p%2Bs/):
  boundary-aware decomposition addresses Fourier boundary artifacts. A plain
  periodic DFT projection is the nearest mathematical baseline here; it must not
  be described as Moisan's Poisson-based decomposition.
- [Salembier/Garrido, Binary Partition Tree, 2000](https://imatge.upc.edu/web/sites/default/files/pub/aSalembier00.pdf):
  hierarchical region representations predate this work. GENOME's axis-aligned
  splitting with quantized means and measured bytes is an engineering choice,
  not an original partition-tree compression invention.
- [Kopf/Lischinski, Depixelizing Pixel Art, 2011](https://johanneskopf.de/publications/pixelart/):
  resolves pixel connectivity before forming smooth contours. Our limited pixel
  tool keeps a discrete grid and explicit protected cells; it is not a
  reproduction of that vectorization algorithm.
- [Dupont et al., COIN, 2021](https://arxiv.org/abs/2103.03123) fits and quantizes
  per-image neural weights. We did not run or ship a neural codec. Its costs
  cannot be inferred from these non-neural experiments.
- [Ellis et al., DreamCoder, 2020](https://arxiv.org/abs/2006.08381) learns program
  abstractions. GENOME does not train a language/library-learning system.

Classification: H1 is least-squares basis fitting applied to a diagnosed sampler
mismatch. H2 is a classical partition-coding reproduction with project-specific
ROI normalization and legal byte accounting. H3 is sparse Fourier modeling and
integer periodic animation, an established-ideas combination. A joint exchange
of representation and ROI allocation is investigated as product integration;
there is no claim of global novelty or a human preference study.
