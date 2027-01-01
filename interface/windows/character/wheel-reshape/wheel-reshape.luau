-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

ui.window("wheel-reshape"):on("cancel", "*", function()
    state.set("wheel-choice.reshaped", "keep")
end)
