package
{
   import flash.text.TextFormat;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.LocalizationData;
   import survarium.messages.MessagePlayerInfo;

   public dynamic class SrvMessagePlayerProfile extends MessagePlayerInfo
   {
      public var btnClose:Button;

      override protected function configUI() : void
      {
         super.configUI();
         btnClose.addEventListener(ButtonEvent.CLICK,onMessageAccept,false,0,true);
         textFieldLabel.visible = false;
         textFieldNickname.x = 40;
         textFieldNickname.width = 500;
         textFieldNickname.height = 31;
         textFieldNickname.y = 5;
         textFieldNickname.setTextFormat(new TextFormat("Calibri",22,0xe4e4de,true,null,null,null,null,"center"));
         var character:Button = getChildByName("btnSkills") as Button;
         if(character)
         {
            character.label = LocalizationData.getName("character");
            character.validateNow();
         }
      }
   }
}
