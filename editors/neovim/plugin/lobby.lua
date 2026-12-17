if vim.g.loaded_lobby then
  return
end
vim.g.loaded_lobby = true

vim.api.nvim_create_user_command("LobbyStart", function()
  require("lobby").start()
end, { desc = "Start a Lobby session (host)" })

vim.api.nvim_create_user_command("LobbyJoin", function(opts)
  require("lobby").join(opts.args)
end, { nargs = "?", desc = "Join a Lobby session by code" })

vim.api.nvim_create_user_command("LobbyLeave", function()
  require("lobby").leave()
end, { desc = "Leave the Lobby session" })

vim.api.nvim_create_user_command("LobbyCopyCode", function()
  require("lobby").copy_code()
end, { desc = "Copy Lobby join code" })

vim.api.nvim_create_user_command("LobbyTerminal", function()
  require("lobby").terminal()
end, { desc = "Open a shared Lobby terminal" })

vim.api.nvim_create_user_command("LobbyStatus", function()
  require("lobby").status()
end, { desc = "Show Lobby session status" })
