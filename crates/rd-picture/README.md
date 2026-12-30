# rd-picture

Pictures held in memory: reads PNG, JPEG and 24-bit BMP files, writes BMP, and draws onto an
[`rd-ui`](../rd-ui) canvas. Applications get it as `rd_sdk::Picture`; a system service depends on
this crate, without the application toolkit.
