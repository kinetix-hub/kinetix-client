-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("imbuing-question")

local function close()
    window:close()
end

window:on("click", "#no", close)
window:on("click", "#ok", close)
window:on("cancel", "*", close)

window:on("submit", "*", function()
    if state.get("imbuing-question.about") == "told" then
        window:close()
    else
        state.set("imbuing-choice.agreed", true)
    end
end)
