#include<std>
#include<windows.h>
#include<xinput.h>

namespace (app.game) {
    numerate GameState {
        PLAYING = 0,
        GAME_OVER = 1
    }

    class Entity[int x, int y, int kind] {
        public void reset(int nx, int ny, int nkind) {
            this.x = nx;
            this.y = ny;
            this.kind = nkind;
        }
    }

    class StarDodge[int width, int height] {
        private int px = 15;
        private int py = 13;
        private int score = 0;
        private int lives = 3;
        private int rumble_ticks = 0;
        private GameState state = GameState.PLAYING;

        public void set_rumble(int low, int high) {
            @c {
                XINPUT_VIBRATION vib;
                ZeroMemory(&vib, sizeof(XINPUT_VIBRATION));
                vib.wLeftMotorSpeed = (WORD)low;
                vib.wRightMotorSpeed = (WORD)high;
                XInputSetState(0, &vib);
            }
        }

        public void run() {
            Entity[] objs = [];
            int i = 0;
            while (i < 10) {
                int rx = std.random.integer -> [1, this.width - 2].get();
                int ry = std.random.integer -> [1, this.height - 4].get();
                int rk = i % 3 == 0 ? 1 : 0;
                objs.add(new Entity[rx, ry, rk]);
                i += 1;
            }

            @c {
                HANDLE hOut = GetStdHandle(STD_OUTPUT_HANDLE);
                CONSOLE_CURSOR_INFO cci;
                GetConsoleCursorInfo(hOut, &cci);
                cci.bVisible = FALSE;
                SetConsoleCursorInfo(hOut, &cci);
                system("cls");
            }

            int frame = 0;
            while (this.state == GameState.PLAYING) {
                int dx = 0;
                int dy = 0;
                bool quit = false;

                xinput.XINPUT_STATE xst;
                @c { ZeroMemory(&xst, sizeof(XINPUT_STATE)); }
                int xr = xinput.XInputGetState(0, &xst);
                if (xr == 0) {
                    int lx = xst.Gamepad.sThumbLX;
                    int ly = xst.Gamepad.sThumbLY;
                    int btns = xst.Gamepad.wButtons;
                    if (lx < -8000 || (btns & 4) != 0) dx = -1;
                    else if (lx > 8000 || (btns & 8) != 0) dx = 1;
                    if (ly > 8000 || (btns & 1) != 0) dy = -1;
                    else if (ly < -8000 || (btns & 2) != 0) dy = 1;
                    if ((btns & 32) != 0) quit = true;
                }

                @c {
                    if (GetAsyncKeyState('A') & 0x8000 || GetAsyncKeyState(VK_LEFT) & 0x8000) dx = -1;
                    if (GetAsyncKeyState('D') & 0x8000 || GetAsyncKeyState(VK_RIGHT) & 0x8000) dx = 1;
                    if (GetAsyncKeyState('W') & 0x8000 || GetAsyncKeyState(VK_UP) & 0x8000) dy = -1;
                    if (GetAsyncKeyState('S') & 0x8000 || GetAsyncKeyState(VK_DOWN) & 0x8000) dy = 1;
                    if (GetAsyncKeyState('Q') & 0x8000 || GetAsyncKeyState(VK_ESCAPE) & 0x8000) quit = true;
                }

                if (quit) break;

                this.px += dx;
                this.py += dy;
                if (this.px < 1) this.px = 1;
                if (this.px > this.width - 2) this.px = this.width - 2;
                if (this.py < 1) this.py = 1;
                if (this.py > this.height - 2) this.py = this.height - 2;

                if (this.rumble_ticks > 0) {
                    this.rumble_ticks -= 1;
                    if (this.rumble_ticks == 0) set_rumble(0, 0);
                }

                if (frame % 2 == 0) {
                    for (Entity e : objs) {
                        e.y += 1;
                        if (e.y >= this.height - 1) {
                            int nx = std.random.integer -> [1, this.width - 2].get();
                            int nk = std.random.integer -> [0, 3].get() == 0 ? 1 : 0;
                            e.reset(nx, 1, nk);
                        }
                    }
                }

                for (Entity e : objs) {
                    if (e.x == this.px && e.y == this.py) {
                        if (e.kind == 1) {
                            this.score += 10;
                            set_rumble(0, 20000);
                            this.rumble_ticks = 3;
                        } else {
                            this.lives -= 1;
                            set_rumble(45000, 45000);
                            this.rumble_ticks = 6;
                            if (this.lives <= 0) this.state = GameState.GAME_OVER;
                        }
                        int nx = std.random.integer -> [1, this.width - 2].get();
                        int nk = std.random.integer -> [0, 3].get() == 0 ? 1 : 0;
                        e.reset(nx, 1, nk);
                    }
                }

                text screen = "";
                int y = 0;
                while (y < this.height) {
                    int x = 0;
                    while (x < this.width) {
                        if (y == 0 || y == this.height - 1) {
                            screen += "-";
                        } else if (x == 0 || x == this.width - 1) {
                            screen += "|";
                        } else if (x == this.px && y == this.py) {
                            screen += "^";
                        } else {
                            text ch = " ";
                            for (Entity e : objs) {
                                if (e.x == x && e.y == y) {
                                    ch = e.kind == 1 ? "*" : "#";
                                    break;
                                }
                            }
                            screen += ch;
                        }
                        x += 1;
                    }
                    screen += "\n";
                    y += 1;
                }

                @c {
                    COORD home = {0, 0};
                    SetConsoleCursorPosition(GetStdHandle(STD_OUTPUT_HANDLE), home);
                }
                std.println -> [%"STAR DODGE (C%) | Score: ${this.score} | Lives: ${this.lives} | Pad/WASD, Q=Quit"%].execute();
                std.print -> [screen].execute();

                frame += 1;
                std.sleep(60);
            }

            set_rumble(0, 0);
            std.println -> [%"\nGAME OVER! Final Score: ${this.score}"%].execute();
        }
    }

    static int main() {
        StarDodge g = new StarDodge[32, 16];
        g.run();
        return 0;
    }
}
