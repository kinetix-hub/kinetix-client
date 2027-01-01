-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("store-message")

local function answer()
    state.set("store-choice.answer", "yes")
end

window:on("cancel", "*", answer)
window:on("submit", "*", answer)
