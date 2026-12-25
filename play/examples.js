// The programs that the page offers, in play/examples. `press` is the button
// that shows what a program is about. play/test.mjs runs every one of them.
(function (root) {
    'use strict';

    root.dynoExamples = [
        { file: 'pump.dy', title: 'A rule on a motor', about: 'The pump stops when the lid opens, in a test with no robot.', press: 'test' },
        { file: 'units.dy', title: 'A wrong unit, an angle too far', about: "Two mistakes that don't build, and the fix for each.", press: 'check' },
        { file: 'airlock.dy', title: 'Two doors, never both open', about: 'Dyno tries every order of events and shows the one that breaks the rule.', press: 'check' },
        { file: 'lift.dy', title: 'A loop against a world that moves', about: 'The test says how the height answers the motor.', press: 'test' },
        { file: 'maps.dy', title: 'Maps and functions as values', about: 'An ordinary program, with nothing to check but what it prints.', press: 'run' },
        { file: 'hello.dy', title: 'A program of your own', about: 'A few lines to start from.', press: 'run' },
    ];
})(typeof self !== 'undefined' ? self : globalThis);
