package survarium.messages
{
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   
   public class MessageAskRelocate extends MessageAsk
   {
      
      public function MessageAskRelocate()
      {
         super();
         _CountPrice.visible = false;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         LocalizationData.addButton(yesBtn,"relocate");
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         if(slider.visible)
         {
            _data.count = slider.value;
         }
         else
         {
            _data.count = 1;
         }
         Message.onClick(_id,"yes",_data);
         var _loc2_:uint = uint(_data.count);
         trace("relocate_ok_clicked",_data.profile,_data.id,_data.dict_id,_data.sourceSlot,_data.targetSlot,_data.count);
         var _loc3_:Array = [{
            "profile":_data.profile,
            "id":_data.id,
            "dict_id":_data.dict_id,
            "sourceSlot":_data.sourceSlot,
            "targetSlot":_data.targetSlot,
            "count":_loc2_
         }];
         _data.onOK(_loc3_);
         _data.onOK = null;
         _data = null;
         parent.removeChild(this);
         content.removeChild(content.getChildAt(0));
      }
   }
}

