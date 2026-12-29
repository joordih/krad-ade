package dev.getkrad.presentation.support;

import java.util.concurrent.Executor;

public record Threads(Executor main, Executor work) {}
