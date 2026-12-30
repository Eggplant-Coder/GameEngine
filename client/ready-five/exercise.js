// Isolated worker only. Use the same practice tools as a player.
self.preparePractice=(world,seat)=>{
  const other=(seat+5)%10;
  const tool=(who,action)=>world.check({op:'practice',route:world.route,seat:who,action});
  for(let i=0;i<10;i++){
    for(let n=1;n<6;n++)tool(i,'LevelUp');
    for(const slot of 'QWER'){
      const error=world.submit(i,{Learn:slot});
      if(error)throw Error(error)
    }
  }
  const x=-365,y=218;
  const distance={Nasus:220,Amumu:755,Kassadin:480,Blitzcrank:800,Veigar:595}[world.roster[seat]]??490;
  const side=seat<5?-1:1,offset=.35355*distance*side;
  tool(seat,{Teleport:{x:x+offset,y:y-offset}});
  tool(other,{Teleport:{x:x-offset,y:y+offset}});
  // Tick zero is published before unpausing. The queued Learn commands
  // go through normal validation on the first active tick.
};
