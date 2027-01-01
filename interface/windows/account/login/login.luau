-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local login = ui.window("login")

login:on("submit", "*", client.login)
login:on("click", "#enter", client.login)

login:on("cancel", "*", function()
    state.set("secret.password", "")
    if not state.get("login.remember") then
        state.set("login.email", "")
    end
end)

login:on("click", "#recover", function()
    client.open_link("recover-account")
end)

login:on("click", "#create", function()
    client.open_link("create-account")
end)

login:on("change", "#language", function()
    client.set_language(state.get("options.language"))
end)
