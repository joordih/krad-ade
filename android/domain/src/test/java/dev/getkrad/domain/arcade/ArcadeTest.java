package dev.getkrad.domain.arcade;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotEquals;
import static org.junit.Assert.assertTrue;

import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.Deque;
import java.util.HashSet;
import java.util.Set;
import org.junit.Test;

public final class ArcadeTest {
    private static final float FRAME = 0.016f;
    private static final int FRAMES_PER_MINUTE = 3_750;
    private static final int[] WIDTHS = {Stage.NARROWEST, 96, 130};
    private static final long SEED = 11;

    private static int bestDemo(Board board) {
        int most = 0;
        for (int frame = 0; frame < FRAMES_PER_MINUTE; frame++) {
            board.step(FRAME);
            assertEquals(Play.DEMO, board.play);
            most = Math.max(most, board.points());
        }
        return most;
    }

    @Test
    public void everyDemoPlaysOnItsOwnAndScoresOnEveryWidth() {
        for (ArcadeGame game : ArcadeGame.values()) {
            for (int width : WIDTHS) {
                int most = bestDemo(game.board(new Dice(SEED), width));
                assertTrue(game + " scored only " + most + " at " + width, most > 5);
            }
        }
    }

    @Test
    public void everySceneStaysInsideItsRows() {
        for (ArcadeGame game : ArcadeGame.values()) {
            Board board = game.board(new Dice(SEED), Stage.NARROWEST);
            Set<Ink> inks = new HashSet<>();
            for (int frame = 0; frame < FRAMES_PER_MINUTE; frame++) {
                board.step(FRAME);
                board.paint((column, row, size, ink) -> {
                    inks.add(ink);
                    assertTrue(
                            game + " paints at row " + row,
                            row >= -Stage.CELL_DOTS && row + size <= Stage.ROWS + Stage.CELL_DOTS);
                });
            }
            assertTrue(inks.contains(Ink.PLAYER));
        }
    }

    @Test
    public void aRunLeftAloneEndsAndTheNextStartsFromZero() {
        for (ArcadeGame game : ArcadeGame.values()) {
            Cabinet cabinet = new Cabinet(game, SEED);
            cabinet.start();
            for (int frame = 0; frame < FRAMES_PER_MINUTE; frame++) {
                cabinet.aim(0);
                cabinet.step(FRAME);
            }
            if (game == ArcadeGame.TOKEN_TRAIL) {
                assertEquals(Play.PLAYING, cabinet.play());
                continue;
            }
            assertEquals(game.toString(), Play.CRASHED, cabinet.play());
            cabinet.start();
            assertEquals(Play.PLAYING, cabinet.play());
            assertEquals(0, cabinet.points());
            cabinet.leave();
            assertEquals(Play.DEMO, cabinet.play());
        }
    }

    @Test
    public void theGamesFollowEachOtherAndComeBack() {
        ArcadeGame game = ArcadeGame.BYTE_RUN;
        Set<ArcadeGame> seen = new HashSet<>();
        while (seen.add(game)) {
            assertEquals(game, ArcadeGame.of(game.id).orElseThrow());
            game = game.next();
        }
        assertEquals(Set.of(ArcadeGame.values()), seen);
        assertFalse(ArcadeGame.of("pong").isPresent());
    }

    @Test
    public void theStageFillsTheWidthWithWholeCells() {
        assertEquals(Stage.NARROWEST, Stage.columnsFitting(100, 5));
        assertEquals(98, Stage.columnsFitting(99, 1));
        assertEquals(Stage.WIDEST, Stage.columnsFitting(9_000, 1));
        assertEquals(Stage.NARROWEST, Stage.columnsFitting(300, 0));
    }

    @Test
    public void theTrailIgnoresAReverseTurnAndQueuesTwo() {
        TokenTrail trail = new TokenTrail(new Dice(SEED), Stage.NARROWEST);
        trail.restart(Play.PLAYING);
        trail.turn(Heading.LEFT);
        assertTrue(trail.turns.isEmpty());
        trail.turn(Heading.UP);
        trail.turn(Heading.LEFT);
        trail.turn(Heading.DOWN);
        assertEquals(2, trail.turns.size());
    }

    @Test
    public void theTrailCrashesIntoItself() {
        TokenTrail trail = new TokenTrail(new Dice(SEED), Stage.NARROWEST);
        trail.restart(Play.PLAYING);
        trail.body.clear();
        Cell[] loop = {new Cell(5, 5), new Cell(5, 6), new Cell(6, 6), new Cell(6, 5), new Cell(6, 4),
                new Cell(5, 4)};
        trail.body.addAll(Arrays.asList(loop));
        trail.step(FRAME);
        while (trail.play == Play.PLAYING && trail.head().equals(loop[0])) {
            trail.step(FRAME);
        }
        assertEquals(Play.CRASHED, trail.play);
    }

    @Test
    public void everyOpenCellOfAMazeIsReachableAndNoneIsADeadEnd() {
        for (int seed = 1; seed < 20; seed++) {
            MazeWalls walls = new MazeWalls(new Dice(seed), Stage.NARROWEST);
            Set<Cell> reached = new HashSet<>(Set.of(MazeWalls.START));
            Deque<Cell> queue = new ArrayDeque<>(reached);
            while (!queue.isEmpty()) {
                Cell at = queue.removeFirst();
                long ways = Heading.ALL.stream().map(at::toward).filter(walls::isOpen).peek(next -> {
                    if (reached.add(next)) {
                        queue.addLast(next);
                    }
                }).count();
                assertTrue("a dead end at " + at + " of " + seed, ways > 1);
            }
            for (int y = 1; y < MazeWalls.HEIGHT; y += 2) {
                for (int x = 1; x < walls.width; x += 2) {
                    assertTrue(reached.contains(new Cell(x, y)));
                }
            }
        }
    }

    @Test
    public void aPatchLetsTheCaretEatABugAndSendsItHome() {
        BugHunt maze = new BugHunt(new Dice(SEED), Stage.NARROWEST);
        maze.restart(Play.PLAYING);
        maze.fright = BugHunt.FRIGHT_TIME;
        maze.bugs.set(0, BugHunt.Bug.at(maze.caret));
        maze.meetBugs();
        assertEquals(Play.PLAYING, maze.play);
        assertEquals(BugHunt.BUG_POINTS, maze.points());
        assertEquals(maze.walls.home(), maze.bugs.get(0).cell());
    }

    @Test
    public void clearingTheMazeStartsAFasterLevelAndKeepsThePoints() {
        BugHunt maze = new BugHunt(new Dice(SEED), Stage.NARROWEST);
        maze.restart(Play.PLAYING);
        float pace = maze.bugPeriod();
        maze.points = 7;
        Arrays.fill(maze.food, null);
        maze.step(FRAME);
        assertEquals(1, maze.level);
        assertEquals(7, maze.points());
        assertTrue(maze.bugPeriod() < pace);
    }

    @Test
    public void aBallLeavesThePaddleTowardTheSideItHit() {
        LineBreak bricks = new LineBreak(new Dice(SEED), Stage.NARROWEST);
        bricks.bounceOffPaddle(bricks.paddle + LineBreak.PADDLE_WIDTH);
        assertTrue(bricks.velocityX > 0 && bricks.velocityY < 0);
        bricks.bounceOffPaddle(bricks.paddle);
        assertTrue(bricks.velocityX < 0 && bricks.velocityY < 0);
    }

    @Test
    public void clearingTheWallBuildsAnotherAndSpeedsTheBallUp() {
        LineBreak bricks = new LineBreak(new Dice(SEED), Stage.NARROWEST);
        bricks.restart(Play.PLAYING);
        float speed = bricks.speed();
        bricks.wall.clear();
        bricks.step(FRAME);
        assertNotEquals(0, bricks.wall.size());
        assertTrue(bricks.speed() > speed);
    }

    @Test
    public void theRunnerJumpsDucksAndStandsUpAgain() {
        ByteRun run = new ByteRun(new Dice(SEED), Stage.NARROWEST);
        run.restart(Play.PLAYING);
        run.act();
        run.step(FRAME);
        assertTrue(run.height > 0);
        run.turn(Heading.DOWN);
        while (run.height > 0) {
            run.step(FRAME);
        }
        assertTrue(run.crouches());
        run.release();
        assertFalse(run.crouches());
    }

    @Test
    public void aTapIsOneJumpAndAHeldFingerKeepsJumping() {
        assertEquals(1, takeoffs(true));
        assertTrue(takeoffs(false) > 2);
    }

    private static int takeoffs(boolean released) {
        OrbitFlip orbit = new OrbitFlip(new Dice(SEED), Stage.NARROWEST);
        orbit.restart(Play.PLAYING);
        orbit.act();
        if (released) {
            orbit.release();
        }
        int jumps = 0;
        for (int tick = 0; tick < 190; tick++) {
            int before = orbit.rider.velocity;
            orbit.tick();
            jumps += orbit.rider.velocity > before && orbit.rider.velocity > 100 ? 1 : 0;
        }
        return jumps;
    }

    @Test
    public void theDemoFinishesALap() {
        OrbitFlip orbit = new OrbitFlip(new Dice(SEED), Stage.NARROWEST);
        assertTrue(bestDemo(orbit) >= OrbitFlip.LAP_POINTS);
    }
}
