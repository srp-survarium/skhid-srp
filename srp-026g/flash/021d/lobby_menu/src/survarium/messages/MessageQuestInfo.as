package survarium.messages
{
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   import survarium.controls.QuestItemRenderer;
   
   public class MessageQuestInfo extends SimpleMessage
   {
      
      public var questRender:QuestItemRenderer = new SrvQuestItemInfo();
      
      public var yesBtn:Button;
      
      public function MessageQuestInfo()
      {
         super();
         addChild(this.questRender);
         if(!this.yesBtn)
         {
            this.yesBtn = new SvButton1();
         }
         addChild(this.yesBtn);
         this.yesBtn.y = this.questRender.height - this.yesBtn.height - 12;
         this.yesBtn.x = (this.questRender.width - this.yesBtn.width) / 2;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this.yesBtn.addEventListener(ButtonEvent.CLICK,this.ohYes,false,0,true);
         if(_data)
         {
            this.questRender.setData(_data);
            this.yesBtn.label = "OK";
         }
      }
      
      protected function ohYes(param1:ButtonEvent) : void
      {
         Message.onClick(_id,"");
         parent.removeChild(this);
      }
   }
}

